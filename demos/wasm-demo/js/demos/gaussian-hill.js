// A Gaussian in 2D: a map with an ellipse and random points, the same as a hill, and its matrix.

import { View, colors, draggable, fade, mix, sequential } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { fixed, formula, live } from "../language.js";
import { matrix } from "../blobs.js";

const REACH = 4.4;
const SIDE = 41;
const POINTS = 1000;
const [SMALLEST, LARGEST] = [0.3, 2.4];
const PLACES = Float64Array.from({ length: 81 }, (_, i) => (REACH * (i - 40)) / 40);
const CIRCLE = Array.from({ length: 73 }, (_, i) => [Math.cos((i * Math.PI) / 36), Math.sin((i * Math.PI) / 36)]);

export function mount(root, { GaussianHill, gaussianHeights, gaussianShares }) {
  const row = h("div", { class: "pair" });
  root.append(row);
  const map = new View(stage(row, "Random points with the ellipse of a Gaussian. Both ends of its axes can be dragged."), { flat: true, fit: [REACH, REACH] });
  const scene = new View(stage(row, "The same Gaussian as a hill in 3D", "grab"), { target: [0, 0.75, 0], fit: [2.9, 2.2], yaw: 0.5, pitch: 0.55 });
  legend(root, [["s1", "Long axis"], ["s2", "Short axis"], ["s3", "The ellipse at 1 σ and at 2 σ"]]);
  const bar = controls(root);
  const within = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const fromSliders = () => {
    const [a, b] = [wide.value, high.value];
    use(new GaussianHill(a * a, together.value * a * b, b * b));
  };
  const wide = bar.slider("Width in x", { min: SMALLEST, max: LARGEST, step: 0.05, value: 1.6, format: (v) => fixed(v) }, fromSliders);
  const high = bar.slider("Width in y", { min: SMALLEST, max: LARGEST, step: 0.05, value: 1.1, format: (v) => fixed(v) }, fromSliders);
  const together = bar.slider("How x and y go together", { min: -0.95, max: 0.95, step: 0.05, value: 0.7, format: (v) => fixed(v) }, fromSliders);
  const numbers = readouts(root, { long: "Long axis", short: "Short axis", angle: "Angle", one: "Points within 1 σ", two: "Points within 2 σ" });
  const box = h("div");
  root.append(box);
  const show = formula(box,
    `Σ = ${matrix([["<var>σ</var><sub>x</sub><sup>2</sup>", "<var>c</var>"], ["<var>c</var>", "<var>σ</var><sub>y</sub><sup>2</sup>"]])}`,
    [["<var>σ</var><sub>x</sub>, <var>σ</var><sub>y</sub>", "the widths in x and in y"], ["<var>c</var>", "the covariance of x and y"]]);

  let hill = null;
  // The ends of both axes, at one standard deviation. While you drag, the first may be the shorter.
  let axes = [];
  let dirty = true;

  function use(next, keepAxes = false) {
    hill?.free();
    hill = next;
    if (!keepAxes) {
      const [long, short, x, y] = hill.ellipse();
      axes = [[long * x, long * y], [-short * y, short * x]];
    }
    dirty = true;
  }

  /** Takes new ends of the axes and moves the sliders to the matrix that belongs to them. */
  function pull(end, other) {
    const [x, y] = end;
    const size = Math.hypot(x, y) || 1;
    const long = within(size, SMALLEST, LARGEST);
    const direction = [x / size, y / size];
    use(GaussianHill.fromAxes(long * direction[0], long * direction[1], other), true);
    const [xx, xy, yy] = hill.covariance();
    [wide.value, high.value, together.value] = [Math.sqrt(xx), Math.sqrt(yy), xy / Math.sqrt(xx * yy)];
    return [[long * direction[0], long * direction[1]], [-other * direction[1], other * direction[0]]];
  }

  draggable(map, () => [
    { at: [...axes[0], 0], reach: 34, move: ([x, y]) => (axes = pull([x, y], Math.hypot(...axes[1]))) },
    {
      at: [...axes[1], 0], reach: 34,
      move: ([x, y]) => {
        // The short axis stays at a right angle to the long one, so its end turns both.
        const [second, first] = pull([x, y], Math.hypot(...axes[0]));
        axes = [[-first[0], -first[1]], second];
      },
    },
  ]);

  const ellipse = (k) => CIRCLE.map(([c, s]) => [0, 1].map((i) => k * (c * axes[0][i] + s * axes[1][i])));

  function drawMap(points) {
    map.clear();
    map.line([-REACH, 0, 0], [REACH, 0, 0], colors.line, 1, { lift: -5 });
    map.line([0, -REACH, 0], [0, REACH, 0], colors.line, 1, { lift: -5 });
    const c = map.context;
    map.push(-4, () => {
      for (let i = 0; i < points.length; i += 3) {
        const [x, y] = map.project([points[i], points[i + 1], 0]);
        c.beginPath();
        c.arc(x, y, 2, 0, 7);
        c.fillStyle = fade(points[i + 2] <= 1 ? colors.s3 : colors.muted, 0.75);
        c.fill();
      }
    });
    // What is left if you only look at x, or only at y: a bell at the lower and at the left edge.
    const [xx, , yy] = hill.covariance();
    const bell = (width) => Array.from(gaussianHeights(0, width, PLACES), (v) => 0.9 * v * width * Math.sqrt(2 * Math.PI));
    const [below, left] = [bell(Math.sqrt(xx)), bell(Math.sqrt(yy))];
    const [edgeX, edgeY] = [-map.width / 2 / map.scale, -map.height / 2 / map.scale];
    map.polygon([[PLACES[0], edgeY, 0], ...below.map((v, i) => [PLACES[i], edgeY + v, 0]), [PLACES.at(-1), edgeY, 0]], { fill: fade(colors.shape, 0.55), lift: -3 });
    map.polygon([[edgeX, PLACES[0], 0], ...left.map((v, i) => [edgeX + v, PLACES[i], 0]), [edgeX, PLACES.at(-1), 0]], { fill: fade(colors.shape, 0.55), lift: -3 });
    map.text([REACH, edgeY, 0], "only x", { dx: -4, dy: -8, align: "right", color: colors.muted });
    map.text([edgeX, REACH, 0], "only y", { dx: 8, dy: 16, color: colors.muted });
    for (const k of [1, 2]) {
      const line = ellipse(k).map((p) => [...p, 0]);
      map.polygon(line, { fill: k === 1 ? fade(colors.s3, 0.14) : undefined, stroke: colors.s3, width: k === 1 ? 2.5 : 1.5, lift: -2 });
    }
    const longest = Math.hypot(...axes[0]) >= Math.hypot(...axes[1]) ? 0 : 1;
    axes.forEach((end, i) => {
      const color = i === longest ? colors.s1 : colors.s2;
      map.arrow([0, 0, 0], [...end, 0], color, 3, 1);
      map.dot([...end, 0], 7, color, { lift: 2 });
    });
    map.flush();
  }

  function drawHill() {
    const heights = hill.heights(SIDE, REACH);
    const top = heights[(SIDE * SIDE - 1) / 2];
    // The y of the map goes away from you, and the height goes up.
    const at = (i, j) => {
      const [x, y] = [i, j].map((k) => (4 * k) / (SIDE - 1) - 2);
      return [x, (1.7 * heights[j * SIDE + i]) / top, -y];
    };
    scene.clear();
    const line = mix(colors.shape, colors.stage, 0.4);
    for (let j = 0; j + 1 < SIDE; j++) {
      for (let i = 0; i + 1 < SIDE; i++) {
        const corners = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        const height = (corners[0][1] + corners[2][1]) / 3.4;
        scene.polygon(corners, { fill: mix(mix(colors.shape, colors.stage, 0.55), sequential(0.15 + 0.7 * height), Math.min(1, 6 * height)), stroke: line, width: 0.5 });
      }
    }
    // On the ellipse, the hill has e to the power of −k²/2 of its height.
    for (const k of [1, 2]) {
      const height = 1.7 * Math.exp(-0.5 * k * k) + 0.02;
      scene.path(ellipse(k).map(([x, y]) => [(2 * x) / REACH, height, (-2 * y) / REACH]), colors.s3, 2.5, { lift: 0.12 });
    }
    scene.line([-2, 0, 2], [2, 0, 2], colors.muted, 1.5);
    scene.line([2, 0, 2], [2, 0, -2], colors.muted, 1.5);
    scene.text([2, 0, 2], "x", { dx: 0, dy: 18, color: colors.muted });
    scene.text([2, 0, -2], "y", { dx: 10, dy: 4, color: colors.muted });
    scene.flush();
  }

  function tell(points) {
    const [xx, xy, yy] = hill.covariance();
    const [long, short, x, y] = hill.ellipse();
    const share = (k) => {
      let inside = 0;
      for (let i = 2; i < points.length; i += 3) inside += points[i] <= k ? 1 : 0;
      return `${((100 * inside) / POINTS).toFixed(0)}% (theory ${(100 * gaussianShares(k)[1]).toFixed(1)}%)`;
    };
    const angle = (Math.atan2(y, x) * 180) / Math.PI;
    numbers.set({ long: `${fixed(long)}`, short: `${fixed(short)}`, angle: `${fixed(angle, 0)}°`, one: share(1), two: share(2) });
    show(`Σ = ${matrix([[live(fixed(xx)), live(fixed(xy))], [live(fixed(xy)), live(fixed(yy))]])} = turn(${fixed(angle, 0)}°) · ${matrix([[live(`${fixed(long)}²`, "s1"), "0"], ["0", live(`${fixed(short)}²`, "s2")]])} · turn(${fixed(-angle, 0)}°)`);
  }

  fromSliders();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || map.dirty) {
        const points = hill.points(POINTS);
        drawMap(points);
        tell(points);
      }
      if (dirty || scene.dirty) drawHill();
      dirty = map.dirty = scene.dirty = false;
    },
  };
}
