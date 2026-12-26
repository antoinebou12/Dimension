// One blob: its shape in 3D, and the ellipse that a camera sees.

import { View, colors, fade } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { axisAngle, multiply } from "../math.js";
import { fixed, formula, live } from "../language.js";
import { matrix, part } from "../blobs.js";

const POINTS = 700;
// The picture of the camera in pixels. At the distance 1, it is one unit high.
const [WIDTH, HEIGHT] = [320, 200];
const CIRCLE = Array.from({ length: 61 }, (_, i) => [Math.cos((i * Math.PI) / 30), Math.sin((i * Math.PI) / 30)]);
const AXES = ["s1", "s2", "s3"];

export function mount(root, { SplatLens, gaussianShares }) {
  const row = h("div", { class: "pair" });
  root.append(row);
  const scene = new View(stage(row, "A camera, its screen, and a blob behind the screen", "photo grab"), { target: [0, 0, -1.5], fit: [1.75, 1.2], yaw: 1.15, pitch: 0.35 });
  const screen = new View(stage(row, "The screen of the camera with the ellipse of the blob", "photo"), { flat: true, fit: [WIDTH / 2, HEIGHT / 2] });
  legend(root, [["s1", "Axis a"], ["s2", "Axis b"], ["s3", "Axis c"], ["ink", "The ellipse at 1 σ and at 2 σ"]]);
  const bar = controls(root);
  const refresh = () => (dirty = true);
  const length = (name, value) => bar.slider(`Size ${name}`, { min: 0.02, max: 0.5, step: 0.01, value, format: (v) => fixed(v) }, refresh);
  const sizes = [length("a", 0.4), length("b", 0.16), length("c", 0.12)];
  const degrees = (v) => `${v}°`;
  const turn = bar.slider("Turn", { min: -90, max: 90, step: 5, value: 25, format: degrees }, refresh);
  const tilt = bar.slider("Tilt", { min: -90, max: 90, step: 5, value: 30, format: degrees }, refresh);
  const away = bar.slider("Distance", { min: 1.5, max: 4, step: 0.1, value: 2.4, format: (v) => v.toFixed(1) }, refresh);
  const side = bar.slider("To the side", { min: -1, max: 1, step: 0.05, value: 0.2, format: (v) => fixed(v) }, refresh);
  const numbers = readouts(root, { turn: "Quaternion w, x, y, z", long: "Long axis on the screen", short: "Short axis on the screen", inside: "Points within 2 σ" });
  const boxes = [h("div"), h("div")];
  root.append(...boxes);
  const showBlob = formula(boxes[0], "Σ = R · S · S<sup>T</sup> · R<sup>T</sup>",
    [["R", "the turn, as a matrix"], ["S", "the three sizes, on a diagonal"]]);
  const showSplat = formula(boxes[1], "Σ′ = J · W · Σ · W<sup>T</sup> · J<sup>T</sup>",
    [["W", "turns the world into the view of the camera"], ["J", "how far the pixel moves if the blob moves a little"]]);
  let dirty = true;

  const table = (values, columns, decimals) =>
    matrix(Array.from({ length: values.length / columns }, (_, i) => Array.from(values.subarray(i * columns, (i + 1) * columns), (v) => live(fixed(v, decimals)))));

  function draw() {
    const center = [side.value, 0, -away.value];
    const radians = (slider) => (slider.value * Math.PI) / 180;
    const [w, x, y, z] = multiply(axisAngle([0, 1, 0], radians(turn)), axisAngle([0, 0, 1], radians(tilt)));
    const lens = new SplatLens(center, sizes.map((s) => s.value), [w, x, y, z], WIDTH, HEIGHT);
    const [splat, points, covariance, toScreen] = [lens.splat(), lens.points(POINTS), lens.covariance(), lens.toScreen()];
    drawScene(center, lens.axes(), splat, points);
    drawScreen(splat, points);
    lens.free();
    const [, , xx, xy, yy, long, short] = splat;
    let inside = 0;
    for (let i = 5; i < points.length; i += 6) inside += points[i] >= Math.exp(-2) ? 1 : 0;
    numbers.set({
      turn: [w, x, y, z].map((v) => fixed(v)).join(", "),
      long: `${fixed(long, 1)} pixels`,
      short: `${fixed(short, 1)} pixels`,
      inside: `${((600 * inside) / points.length).toFixed(1)}% (theory ${(100 * gaussianShares(2)[1]).toFixed(1)}%)`,
    });
    showBlob(`Σ = ${table(covariance, 3, 3)}`);
    showSplat(part(`J · W = ${table(toScreen, 3, 0)}`) + part(`Σ′ = ${table(Float32Array.of(xx, xy, xy, yy), 2, 0)}`));
  }

  /** The place of a pixel on the screen in front of the camera. */
  const onScreen = (x, y) => [(x - WIDTH / 2) / HEIGHT, (HEIGHT / 2 - y) / HEIGHT, -1];
  const ellipse = ([cx, cy, , , , long, short, dx, dy], k) =>
    CIRCLE.map(([c, s]) => [cx + k * (c * long * dx - s * short * dy), cy + k * (c * long * dy + s * short * dx)]);
  const visible = (x, y) => x > 0 && x < WIDTH && y > 0 && y < HEIGHT;

  function drawScene(center, axes, splat, points) {
    scene.clear();
    const corners = [[0, 0], [WIDTH, 0], [WIDTH, HEIGHT], [0, HEIGHT]].map((p) => onScreen(...p));
    scene.polygon(corners, { fill: fade(colors.shape, 0.45), stroke: colors.muted, width: 1.5 });
    for (const corner of corners) scene.line([0, 0, 0], corner, colors.muted, 1);
    scene.line([0, 0, 0], center, colors.muted, 1.5, { dash: [4, 4] });
    scene.dot([0, 0, 0], 6, colors.ink);
    scene.text([0, 0, 0], "Camera", { dx: 0, dy: 22, align: "center" });
    scene.text(corners[1], "Screen", { dx: 0, dy: -8, align: "center" });
    const dots = (color, size, place) =>
      scene.push(-1e3, (c) => {
        c.fillStyle = color;
        for (let i = 0; i < points.length; i += 6) {
          const at = place(i);
          if (!at) continue;
          const [x, y] = scene.project(at);
          c.fillRect(x - size / 2, y - size / 2, size, size);
        }
      });
    dots(fade(colors.muted, 0.6), 2, (i) => [points[i], points[i + 1], points[i + 2]]);
    dots(fade(colors.ink, 0.35), 1.5, (i) => visible(points[i + 3], points[i + 4]) && onScreen(points[i + 3], points[i + 4]));
    for (const k of [1, 2]) {
      const line = ellipse(splat, k);
      for (let i = 1; i < line.length; i++)
        if (visible(...line[i - 1]) && visible(...line[i])) scene.line(onScreen(...line[i - 1]), onScreen(...line[i]), colors.ink, 3 - k, { lift: 0.01 });
    }
    // Three rings on the surface at one standard deviation, one through each pair of axes.
    const axis = [0, 1, 2].map((i) => axes.subarray(3 * i, 3 * i + 3));
    for (const [a, b] of [[0, 1], [1, 2], [2, 0]]) {
      const ring = CIRCLE.map(([u, v]) => center.map((m, i) => m + u * axis[a][i] + v * axis[b][i]));
      scene.path(ring, colors.muted, 1.2);
    }
    axis.forEach((v, i) => scene.arrow(center, [...v], colors[AXES[i]], 3, 0.5));
    scene.flush();
  }

  function drawScreen(splat, points) {
    const { context: c, scale } = screen;
    screen.clear();
    const place = (x, y) => [screen.width / 2 + (x - WIDTH / 2) * scale, screen.height / 2 + (y - HEIGHT / 2) * scale];
    c.save();
    c.beginPath();
    c.rect(...place(0, 0), WIDTH * scale, HEIGHT * scale);
    c.fillStyle = fade(colors.shape, 0.45);
    c.fill();
    c.clip();
    c.fillStyle = fade(colors.muted, 0.7);
    for (let i = 0; i < points.length; i += 6) {
      const [x, y] = place(points[i + 3], points[i + 4]);
      c.fillRect(x - 1.25, y - 1.25, 2.5, 2.5);
    }
    for (const k of [1, 2]) {
      c.beginPath();
      ellipse(splat, k).forEach((p) => c.lineTo(...place(...p)));
      c.strokeStyle = colors.ink;
      c.lineWidth = 3 - 0.75 * k;
      c.stroke();
    }
    c.restore();
  }

  return {
    redraw: refresh,
    frame() {
      if (dirty || scene.dirty || screen.dirty) draw();
      dirty = scene.dirty = screen.dirty = false;
    },
  };
}
