// Two triangles on a coarse grid of pixels, with the three edge functions at one pixel.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";

const [WIDTH, HEIGHT] = [20, 13];
const NAMES = ["A", "B", "C", "D"];
const START = [[2.5, 10.5], [7.5, 1.5], [15.5, 9.5], [18.5, 2.5]];
const TRIANGLES = [[0, 1, 2], [1, 3, 2]];

export function mount(root, { rasterTriangle, samplePoints }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A grid of pixels with two triangles that share a side. The corners can be dragged.");
  const side = h("div");
  split.append(side);
  const edges = readouts(side, { "edge-0": "Side BC", "edge-1": "Side CA", "edge-2": "Side AB", sum: "Sum" });
  const weights = readouts(side, { "weight-0": "Part of A", "weight-1": "Part of B", "weight-2": "Part of C" });
  const counts = readouts(side, { filled: "Pixels of both triangles", twice: "Pixels in both at once" });
  legend(root, [["s1", "Triangle ABC"], ["s2", "Triangle BDC"], ["s3", "The pixel that you look at"]]);
  const say = caption(root);
  const bar = controls(root);
  const snap = bar.toggle("Corners snap to pixel centers", true, () => {
    corners.forEach((c, i) => moveCorner(i, c));
    update();
  });
  const points = bar.select("Points per pixel", [["1", "1, the center"], ["4", "4"], ["8", "8"]], "1", () => update());
  const keys = bar.select("Arrow keys move", [["pixel", "the pixel"], ...NAMES.map((n, i) => [String(i), `corner ${n}`])], "pixel");
  bar.button("Start again", () => {
    START.forEach((c, i) => (corners[i] = [...c]));
    probe = [8, 6];
    update();
  });

  const view = new View(canvas, { flat: true, fit: [WIDTH / 2 + 0.3, HEIGHT / 2 + 0.3] });
  const corners = START.map((c) => [...c]);
  let probe = [8, 6];
  let cells = [];
  let offsets = [];
  let dirty = true;

  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
  const world = ([x, y]) => [x - WIDTH / 2, HEIGHT / 2 - y, 0];
  const pixel = ([x, y]) => [x + WIDTH / 2, HEIGHT / 2 - y];

  function moveCorner(i, [x, y]) {
    const place = (v, size) => clamp(snap.checked ? Math.floor(v) + 0.5 : v, 0.5, size - 0.5);
    corners[i] = [place(x, WIDTH), place(y, HEIGHT)];
  }

  function update() {
    cells = TRIANGLES.map((t) => rasterTriangle(new Float32Array(t.flatMap((i) => corners[i])), WIDTH, HEIGHT, Number(points.value)));
    offsets = samplePoints(Number(points.value));
    dirty = true;
  }

  draggable(view, () => corners.map((c, i) => ({
    at: world(c),
    reach: 26,
    move(p) {
      moveCorner(i, pixel(p));
      update();
    },
  })));
  canvas.addEventListener("pointermove", (e) => {
    if (view.busy) return;
    const [x, y] = pixel(view.unproject(e));
    if (x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT) return;
    const next = [Math.floor(x), Math.floor(y)];
    if (next[0] === probe[0] && next[1] === probe[1]) return;
    probe = next;
    dirty = true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const [dx, dy] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key] ?? [0, 0];
    if (!dx && !dy) return;
    e.preventDefault();
    if (keys.value === "pixel") {
      probe = [clamp(probe[0] + dx, 0, WIDTH - 1), clamp(probe[1] + dy, 0, HEIGHT - 1)];
      dirty = true;
    } else {
      const i = Number(keys.value);
      moveCorner(i, [corners[i][0] + dx, corners[i][1] + dy]);
      update();
    }
  });

  function draw() {
    view.clear();
    const tones = [colors.s1, colors.s2];
    for (let y = 0; y < HEIGHT; y++) {
      for (let x = 0; x < WIDTH; x++) {
        const box = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]].map(world);
        view.polygon(box, { stroke: colors.line, lift: -5 });
        cells.forEach((c, t) => {
          const covered = c.length ? c[5 * (y * WIDTH + x) + 4] : 0;
          if (covered > 0) view.polygon(box, { fill: fade(tones[t], 0.62 * covered), lift: -4 + t });
        });
        for (let k = 0; k < offsets.length; k += 2)
          view.dot(world([x + offsets[k], y + offsets[k + 1]]), offsets.length > 2 ? 1.1 : 1.7, colors.muted, { ring: false, lift: -1 });
      }
    }
    TRIANGLES.forEach((t, k) => view.path([...t, t[0]].map((i) => world(corners[i])), tones[k], 2.2, { lift: 2 }));
    // The three lines from the pixel cut the triangle into the areas that the edge functions measure.
    const center = [probe[0] + 0.5, probe[1] + 0.5];
    for (const i of TRIANGLES[0]) view.line(world(center), world(corners[i]), colors.s3, 1.5, { dash: [5, 4], lift: 3 });
    const frame = [[0, 0], [1, 0], [1, 1], [0, 1]].map(([a, b]) => world([probe[0] + a, probe[1] + b]));
    view.polygon(frame, { stroke: colors.s3, width: 3, lift: 4 });
    corners.forEach((c, i) => {
      view.dot(world(c), 7, colors.ink, { lift: 5 });
      view.text(world(c), NAMES[i], { dx: c[0] < WIDTH / 2 ? -20 : 11, dy: c[1] < HEIGHT / 2 ? -9 : 16 });
    });
    view.flush();
  }

  function show() {
    const at = probe[1] * WIDTH + probe[0];
    const [first, second] = cells;
    const owns = (c) => c.length > 0 && c[5 * at + 3] === 1;
    const filled = (c) => Array.from({ length: WIDTH * HEIGHT }, (_, i) => c.length > 0 && c[5 * i + 3] === 1);
    const [a, b] = cells.map(filled);
    counts.set({ filled: a.filter((v, i) => v || b[i]).length, twice: a.filter((v, i) => v && b[i]).length });
    if (!first.length) {
      edges.set({ "edge-0": "–", "edge-1": "–", "edge-2": "–", sum: 0 });
      weights.set({ "weight-0": "–", "weight-1": "–", "weight-2": "–" });
      say("The corners A, B and C are on one line, so the triangle has no area and no pixels.");
      return;
    }
    const values = Array.from(first.slice(5 * at, 5 * at + 3));
    const sum = values.reduce((s, v) => s + v, 0);
    edges.set({ ...Object.fromEntries(values.map((v, i) => [`edge-${i}`, signed(v)])), sum: digits(sum, 4) });
    weights.set(Object.fromEntries(values.map((v, i) => [`weight-${i}`, `${Math.round((100 * v) / sum)}%`.replace("-", "−")])));
    const zero = values.some((v) => v === 0);
    const negative = values.filter((v) => v < 0).length;
    if (negative) say(`${negative === 1 ? "One value is" : "Two values are"} negative, so the center is outside of ABC.${owns(second) ? " It belongs to BDC." : ""}`);
    else if (!zero) say("All three values are positive, so the center is inside of ABC, and the pixel belongs to it.");
    else if (owns(first)) say("The center is exactly on a side. It is a left side or a flat top side, so ABC keeps the pixel.");
    else say(`The center is exactly on a side, but it is a right or a bottom one. So ABC does not take the pixel${owns(second) ? ", and its neighbor BDC does." : "."}`);
  }

  update();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!dirty && !view.dirty) return;
      draw();
      show();
      dirty = view.dirty = false;
    },
  };
}

const signed = (v) => (v > 0 ? "+" : "") + digits(v, 4).replace("-", "−");
