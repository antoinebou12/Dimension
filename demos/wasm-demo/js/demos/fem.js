// A rubber bar made of triangles. The pointer pulls at its end, and one triangle shows its numbers.

import { View, colors, diverging, draggable, mix, sequential } from "../view.js";
import { Stopwatch, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { matrix } from "../blobs.js";

const LENGTH = 0.2;
const HALF = 0.02;
/** Newtons at the ends of the sliders. */
const MOST = 5;
/** Meters of arrow for a newton. */
const ARROW = 0.0045;
const FRAME = 1 / 60;
const STEPS = 2;
/** The color scale ends here, in pascals. */
const STRONG = 2e5;

const kilo = (pascals) => `${digits(pascals / 1000, 3)} kPa`;
const fixed = (x, n) => (Math.abs(x) < 0.5 * 10 ** -n ? 0 : x).toFixed(n).replace("-", "−");

const change = (stretch) => `${stretch > 1 ? "+" : ""}${fixed(100 * (stretch - 1), 1)}%`;

export function mount(root, { FemBar }) {
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A rubber bar made of triangles, held by a wall on its left. You can pull its right end and pick a triangle.", "tall");
  legend(left, [["high", "Pulled"], ["mid", "No stress"], ["low", "Pushed"], ["seq-1", "Von Mises stress"], ["s2", "Picked triangle"], ["s3", "Force of your hand"]]);
  const title = h("h3");
  right.append(title);
  const lens = stage(right, "The picked triangle at rest and now. A circle on it becomes an ellipse.", "low");
  const sums = h("div", { class: "formulas" });
  right.append(sums);

  const bar = controls(root);
  const down = bar.slider("Force down", { min: -MOST, max: MOST, step: 0.1, value: 3, format: (v) => `${v} N` }, () => limit(out, down));
  const out = bar.slider("Force along the bar", { min: -MOST, max: MOST, step: 0.1, value: 0, format: (v) => `${v} N` }, () => limit(down, out));
  const young = bar.slider("Stiffness", { min: 1, max: 10, step: 0.5, value: 1, format: (v) => `${v} MPa` }, () => harder());
  const poisson = bar.slider("Poisson’s ratio ν", { min: 0, max: 0.49, step: 0.01, value: 0.4 }, () => harder());
  const rows = bar.select("Triangles", [["2", "40"], ["4", "160"], ["8", "640"]], "4", () => build());
  const color = bar.select("Color", [["along", "Stress along the bar"], ["mises", "Von Mises stress"]], "along", () => (dirty = true));
  bar.button("Let go", () => {
    down.value = out.value = 0;
    model.release();
    wake();
  });
  const numbers = readouts(root, { tip: "The end moved by", most: "Strongest stress", rounds: "Rounds of Newton’s method", time: "Computing time for a picture" });

  const view = new View(canvas, { flat: true, target: [0.106, 0, 0], fit: [0.136, 0.143] });
  const small = new View(lens, { flat: true });
  const watch = new Stopwatch();
  let model = null;
  let triangles = [];
  let picked = 0;
  /** Where the pointer pulls. */
  let hand = null;
  let dirty = true;
  /** The bar computes until it is quiet, and `rest` counts quiet pictures. */
  let rest = 0;
  let spare = 0;

  const wake = () => (rest = 0);
  /** Both parts of the force together are at most `MOST`, so one slider may push the other back. */
  function limit(other, moved) {
    const most = Math.sqrt(MOST ** 2 - moved.value ** 2);
    if (Math.abs(other.value) > most) other.value = Math.trunc(10 * Math.sign(other.value) * most) / 10;
    wake();
  }
  function harder() {
    model.setStiffness(1e6 * young.value, poisson.value);
    wake();
  }

  function build() {
    const row = Number(rows.value);
    model?.free();
    model = new FemBar(row, 1e6 * young.value, poisson.value);
    model.settle(out.value, -down.value);
    triangles = model.triangles();
    // The lower corner next to the wall is where a bar that is bent down is pushed the most.
    picked = 0;
    watch.value = 0;
    wake();
    dirty = true;
  }

  /** The triangle under a place, or none. */
  function find([x, y]) {
    const p = model.points();
    for (let t = 0; t < triangles.length; t += 3) {
      const [a, b, c] = [0, 1, 2].map((k) => [p[2 * triangles[t + k]], p[2 * triangles[t + k] + 1]]);
      const side = (p, q) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
      if (side(a, b) >= 0 && side(b, c) >= 0 && side(c, a) >= 0) return t / 3;
    }
    return -1;
  }

  const handle = () => {
    const [x, y] = model.tip();
    return [x + ARROW * out.value, y - ARROW * down.value, 0];
  };
  draggable(view, () => [{
    at: handle(),
    reach: 30,
    move: (place) => (hand = place),
  }]);
  /** The arrow is like a short spring between the end of the bar and the pointer. */
  function follow() {
    if (!view.busy || !hand) return void (hand = null);
    const tip = model.tip();
    const [fx, fy] = [(hand[0] - tip[0]) / ARROW, (hand[1] - tip[1]) / ARROW];
    const less = Math.min(1, MOST / Math.hypot(fx, fy));
    out.value = less * fx;
    down.value = -less * fy;
    wake();
  }
  canvas.addEventListener("pointerdown", (event) => {
    if (view.busy) return;
    const found = find(view.unproject(event));
    if (found >= 0) picked = found;
    dirty = true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (event) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!step) return;
    event.preventDefault();
    picked = (picked + step + triangles.length / 3) % (triangles.length / 3);
    dirty = true;
  });

  const paint = ([along, mises]) =>
    color.value === "along" ? diverging(along / STRONG) : mix(colors.mid, sequential(1), Math.min(1, mises / STRONG));

  function draw() {
    const p = model.points();
    const stresses = model.stresses();
    const at = (i) => [p[2 * i], p[2 * i + 1], 0];
    view.clear();
    // The wall, and the bar without a load.
    view.polygon([[-0.025, -0.05, 0], [0, -0.05, 0], [0, 0.05, 0], [-0.025, 0.05, 0]], { fill: colors.shape, lift: -9 });
    view.polygon([[0, -HALF, 0], [LENGTH, -HALF, 0], [LENGTH, HALF, 0], [0, HALF, 0]], { stroke: colors.muted, width: 1, lift: -8 });
    let most = 0;
    for (let t = 0; t < triangles.length / 3; t++) {
      const stress = [stresses[2 * t], stresses[2 * t + 1]];
      most = Math.max(most, color.value === "along" ? Math.abs(stress[0]) : stress[1]);
      const fill = paint(stress);
      view.polygon([0, 1, 2].map((k) => at(triangles[3 * t + k])), { fill, stroke: mix(fill, colors.ink, 0.35), width: 0.7 });
    }
    view.polygon([0, 1, 2].map((k) => at(triangles[3 * picked + k])), { stroke: colors.s2, width: 3, lift: 2 });
    const tip = [...model.tip(), 0];
    const force = Math.hypot(out.value, down.value);
    const end = handle();
    if (force > 0.05) {
      view.arrow(tip, [end[0] - tip[0], end[1] - tip[1], 0], colors.s3, 5, 5);
      view.text(end, `${digits(force, 2)} N`, { dx: end[0] > 0.2 ? -14 : 14, dy: 5, align: end[0] > 0.2 ? "right" : "left", color: colors.s3 });
    } else {
      view.dot(end, 8, colors.s3, { lift: 5 });
      view.text(end, "Pull here", { dx: 14, dy: 5, color: colors.s3 });
    }
    view.flush();
    numbers.set({ tip: `${digits(1000 * Math.hypot(tip[0] - LENGTH, tip[1]), 3)} mm`, most: kilo(most) });
    explain(paint([stresses[2 * picked], stresses[2 * picked + 1]]));
  }

  /** The picked triangle: at rest, now, and as numbers. */
  function explain(fill) {
    const [a, b, c, d, xx, yy, xy, sx, sy, sxy, mises, long, , , short] = model.triangle(picked);
    const { context: g, width, height } = small;
    const row = Number(rows.value);
    const p = model.points();
    // All triangles are half of a square, with the same corners at rest up to a turn.
    const spots = [0, 1, 2].map((k) => {
      const i = triangles[3 * picked + k];
      return [Math.floor(i / (row + 1)), i % (row + 1)];
    });
    const middle = [0, 1].map((k) => (spots[0][k] + spots[1][k] + spots[2][k]) / 3);
    const now = [0, 1].map((k) => [0, 1, 2].reduce((s, j) => s + p[2 * triangles[3 * picked + j] + k], 0) / 3);
    const size = 0.52 * Math.min(height, 0.5 * width);
    const cell = (2 * HALF) / row;
    small.clear();
    const shape = (points, center, stroke, inside) => {
      g.beginPath();
      points.forEach(([x, y], i) => g[i ? "lineTo" : "moveTo"](center + size * x, 0.5 * height - size * y));
      g.closePath();
      if (inside) {
        g.fillStyle = inside;
        g.fill();
      }
      g.strokeStyle = stroke;
      g.lineWidth = 2;
      g.lineJoin = "round";
      g.stroke();
    };
    const before = spots.map((s) => [s[0] - middle[0], s[1] - middle[1]]);
    const after = [0, 1, 2].map((k) => [0, 1].map((j) => (p[2 * triangles[3 * picked + k] + j] - now[j]) / cell));
    const circle = Array.from({ length: 48 }, (_, i) => [0.22 * Math.cos((i * Math.PI) / 24), 0.22 * Math.sin((i * Math.PI) / 24)]);
    const [first, second] = [0.25 * width, 0.75 * width];
    shape(before, first, colors.muted);
    shape(circle, first, colors.muted);
    shape(before, second, colors.line);
    shape(after, second, colors.s2, fill);
    shape(circle.map(([x, y]) => [a * x + b * y, c * x + d * y]), second, colors.ink);
    g.font = "600 13px system-ui, sans-serif";
    g.textAlign = "center";
    g.fillStyle = colors.muted;
    g.fillText("At rest", first, 20);
    g.fillText("Now", second, 20);

    title.textContent = `Triangle ${picked + 1} of ${triangles.length / 3}`;
    const table = (rows, n) => matrix(rows.map((r) => r.map((v) => fixed(v, n))));
    sums.innerHTML = [
      `<var>F</var> = ${table([[a, b], [c, d]], 3)}`,
      `<var>E</var> = ${table([[xx, xy], [xy, yy]], 3)}`,
      `<var>S</var> = ${table([[sx / 1000, sxy / 1000], [sxy / 1000, sy / 1000]], 1)} kPa`,
    ].map((line) => `<div class="formula live">${line}</div>`).join("")
      + `<div class="symbols"><div data-value="long">Longest way: ${change(long)}</div><div data-value="short">Shortest way: ${change(short)}</div><div data-value="mises">Von Mises stress: ${kilo(mises)}</div></div>`;
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      follow();
      // One picture of the simulation for each 1/60 s, also on a screen that is faster or slower.
      spare = Math.min(spare + dt, 2 * FRAME);
      const count = Math.round(spare / FRAME);
      spare -= count * FRAME;
      if (count && rest < 20) {
        const before = model.tip();
        let rounds = 0;
        watch.run(() => {
          for (let i = 0; i < count; i++) rounds = model.advance(out.value, -down.value, FRAME, STEPS) / STEPS;
        });
        const after = model.tip();
        const still = Math.hypot(after[0] - before[0], after[1] - before[1]) < 1e-6;
        rest = still && !view.busy ? rest + 1 : 0;
        numbers.set({ rounds: digits(rounds, 2), time: `${digits(watch.value, 2)} ms` });
        dirty = true;
      }
      if (dirty || view.dirty || small.dirty) draw();
      dirty = view.dirty = small.dirty = false;
    },
  };
}
