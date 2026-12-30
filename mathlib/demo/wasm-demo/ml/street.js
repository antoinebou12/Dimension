// The training of an SVM as a map, or as a landscape whose height is the decision value. Both demos
// about the SVM use it.

import { colors, draggable, fade, mix, rgb } from "../../demos/js/view.js";
import { strokePieces } from "../../demos/js/fields.js";
import { Ground, MovingBlock } from "../../demos/js/ground.js";
import { Pixels } from "../../demos/js/pixels.js";
import { algorithm, caption, choice, controls, h, player, readouts, stage } from "../../demos/js/ui.js";
import { View } from "../../demos/js/view.js";
import { AREA, flat, generator, holdStill, inside } from "./points.js";

const COLUMNS = 140;
/** At most about this many pictures of a long training. */
const PICTURES = 70;
const SIDES = { 1: "s1", "-1": "s2" };

const LINES = [
  [0, "all weights = 0", "", "start"],
  [0, "*repeat*:", "", "step"],
  [1, "take the two points that disagree most", "About the place of the border", "step"],
  [1, "change both weights", "From 0 to C, by the best amount", "step"],
  [0, "*until* no two disagree", "By more than 0.001", "end"],
];

/** The states of a training to show: all of a short one, and fewer and fewer of a long one. */
function pictures(count) {
  if (count <= PICTURES) return Array.from({ length: count + 1 }, (_, k) => k);
  const start = 20;
  const more = Array.from({ length: PICTURES - start }, (_, i) => Math.round(start * (count / start) ** ((i + 1) / (PICTURES - start))));
  return [...new Set([...Array.from({ length: start }, (_, k) => k), ...more, count])];
}

/** Pieces of the line where a grid has a value, as x and y of both ends. */
function contour(grid, columns, rows, [left, bottom, right, top], level) {
  const [dx, dy] = [(right - left) / (columns - 1), (top - bottom) / (rows - 1)];
  const out = [];
  for (let j = 0; j + 1 < rows; j++) {
    for (let i = 0; i + 1 < columns; i++) {
      const k = j * columns + i;
      const [a, b, c, d] = [grid[k] - level, grid[k + 1] - level, grid[k + columns + 1] - level, grid[k + columns] - level];
      const code = (a > 0) + 2 * (b > 0) + 4 * (c > 0) + 8 * (d > 0);
      if (code === 0 || code === 15) continue;
      const [x, y] = [left + i * dx, top - j * dy];
      const cuts = [];
      if (a > 0 !== b > 0) cuts.push([x + (dx * a) / (a - b), y]);
      if (b > 0 !== c > 0) cuts.push([x + dx, y - (dy * b) / (b - c)]);
      if (d > 0 !== c > 0) cuts.push([x + (dx * d) / (d - c), y - dy]);
      if (a > 0 !== d > 0) cuts.push([x, y - (dy * a) / (a - d)]);
      for (let n = 0; n + 1 < cuts.length; n += 2) out.push([...cuts[n], ...cuts[n + 1]]);
    }
  }
  return out;
}

/**
 * `examples` have a name, `make(random)` with the blue and the orange points, and the first `price`.
 * With `bump`, the border is curved, and an example has the first width of the bumps, too.
 */
export function street(root, lib, { examples, bump = false, solid = false, label, verdict }) {
  const example = choice(root, "Example", Object.entries(examples).map(([id, e]) => [id, e.name]), Object.keys(examples)[0], () => load());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const view = new Ground(left, label, { className: "tall", tall: bump ? 0.75 : 0.65, yaw: 0.45, pitch: 0.62, solid, ...AREA });
  const steps = player(left, { label: "Picture", interval: 0.9, onChange: () => ((held = null), show()) });
  const say = caption(left);
  const row = controls(left);
  const power = (v) => 10 ** v;
  const short = (v) => String(Number(v.toPrecision(2)));
  const wide = bump && row.slider("Width of a bump", { min: -1, max: 0.7, step: 0.05, value: 0, format: (v) => `${short(power(v))}, γ = ${short(gamma(v))}` }, () => run());
  const price = row.slider("Price C", { min: -2, max: 2, step: 0.25, value: 0, format: (v) => short(power(v)) }, () => run());
  const color = row.select("New points", [["1", "Blue"], ["-1", "Orange"]], "1");
  const numbers = readouts(right, bump
    ? { vectors: "Support vectors", wrong: "Wrong side", steps: "Training steps" }
    : { width: "Street width", vectors: "Support vectors", wrong: "Wrong side", steps: "Training steps" });
  right.append(h("h3", {}, "The weights"));
  const bars = new View(stage(right, "The weights of the support vectors, blue and orange", "weights-stage"), { flat: true });
  const mark = algorithm(right, LINES);

  let points = [];
  let sides = [];
  let training = null;
  let shown = [0];
  let weights = [];
  /** A point that the reader drags, and whether it had a weight before. */
  let held = null;
  /** The decision values at the corners of a grid: the ones of the step, and the ones on the picture. */
  let grid = null;
  let limit = 1;
  let block = null;
  let image = null;
  let dirty = true;

  /** The width of a bump is where it has 61 % of its height. */
  function gamma(v) {
    return 1 / (2 * power(v) ** 2);
  }

  const state = () => shown[Math.min(steps.step, shown.length - 1)];
  const atEnd = () => state() === training.length;

  function load() {
    const { make, price: c, width } = examples[example.value];
    const [blue, orange] = make(generator(7));
    points = [...blue, ...orange].map(inside);
    sides = [...blue.map(() => 1), ...orange.map(() => -1)];
    price.value = Math.log10(c);
    if (bump) wide.value = Math.log10(width);
    held = null;
    steps.restart();
    run();
  }

  function run() {
    const stay = training !== null && atEnd();
    training?.free();
    training = new lib.WasmSvmSteps(flat(points), Float64Array.from(sides), bump ? gamma(wide.value) : 0, power(price.value));
    shown = pictures(training.length);
    const last = shown.length - 1;
    const kept = held;
    steps.setMax(last, stay ? last : Math.min(steps.step, last));
    held = kept;
    show();
  }

  function show() {
    const k = state();
    weights = Array.from(training.weights(k));
    const values = training.values(k);
    const line = Array.from(training.line(k));
    const size = Math.hypot(line[0], line[1]);
    const vectors = weights.filter((w) => w > 0).length;
    numbers.set({
      vectors: `${vectors} of ${points.length}`,
      wrong: k ? sides.filter((side, i) => side * values[i] <= 0).length : "–",
      steps: k,
      ...(bump ? {} : { width: size > 1e-9 ? (2 / size).toFixed(2) : "–" }),
    });
    mark(k === 0 ? "start" : atEnd() ? "end" : "step");
    say(describe(k, vectors));
    if (grid) grid.stale = true;
    dirty = true;
  }

  function describe(k, vectors) {
    const it = bump ? "border" : "street";
    if (held && atEnd()) {
      if (!held.weight && !weights[held.i]) return `This point has the weight 0. Drag it as you like: the ${it} does not move, as long as the point stays ${bump ? "behind the thin line of its color" : "outside of it"}.`;
      return `This point is a support vector. It holds the ${it}, so the ${it} moves with it.`;
    }
    if (k === 0) return bump ? "All weights are 0, so the land is flat, and there is no border yet." : "All weights are 0, so there is no street yet.";
    if (!atEnd()) {
      const before = shown[steps.step - 1] ?? 0;
      const gap = training.gap(k - 1);
      const now = k - before > 1 ? `Steps ${before + 1} to ${k}: in the last one, two points` : `Step ${k}: two points`;
      return `${now} disagreed by ${gap.toFixed(gap < 0.1 ? 3 : 2)} about the place of the border. Both got a new weight${bump ? ", which is the height of their bumps" : ""}.`;
    }
    const who = vectors === points.length ? `Every point holds the ${it}.` : `${vectors} points hold the ${it}, and all others have the weight 0.`;
    return `Done. ${who} ${verdict({ example: example.value, price: power(price.value), width: bump ? power(wide.value) : 0 })}`;
  }

  /** The decision values for the picture. They glide from one step to the next. */
  function sample() {
    const area = view.solid ? view.land : view.area;
    const key = area.join();
    if (grid && grid.key === key && !grid.stale) return;
    const columns = COLUMNS;
    const rows = Math.round((COLUMNS * (area[3] - area[1])) / (area[2] - area[0]));
    const goal = training.picture(state(), area, columns, rows);
    const last = atEnd() ? goal : training.picture(training.length, area, columns, rows);
    limit = Math.max(bump ? 1.6 : 5, 1.02 * last.reduce((most, v) => Math.max(most, Math.abs(v)), 0));
    const same = grid && grid.key === key && !view.busy;
    grid = { key, area, columns, rows, goal, now: same ? grid.now : goal.slice(), stale: false };
  }

  /** Moves the picture closer to the current step. False when it has arrived. */
  function glide(dt) {
    if (!grid) return false;
    const { goal, now } = grid;
    const part = 1 - Math.exp(-9 * dt);
    let most = 0;
    for (let k = 0; k < now.length; k++) {
      const way = goal[k] - now[k];
      now[k] += part * way;
      most = Math.max(most, Math.abs(way));
    }
    if (most > 1e-3) return true;
    now.set(goal);
    return most > 0;
  }

  const up = (v) => Math.max(0, Math.min(1, 0.5 + v / (2 * limit)));

  /** Colors for heights from 0 to 1. The street is pale, and the ground on both sides is not. */
  function palette() {
    const out = new Uint8Array(768);
    const strong = view.solid ? [0.18, 0.4, 0.72, 1] : [0.05, 0.13, 0.3, 0.42];
    for (let i = 0; i < 256; i++) {
      const v = (i / 251 - 0.5) * 2 * limit;
      const t = Math.abs(v);
      const [a, b, c, d] = strong;
      const part = t < 1 ? a + (b - a) * t : c + (d - c) * Math.min(1, (t - 1) / (limit - 1));
      out.set(rgb(mix(colors.stage, colors[v > 0 ? "s1" : "s2"], part)), 3 * i);
    }
    return out;
  }

  function drawLand() {
    const { now, area, columns, rows } = grid;
    const tones = palette();
    if (view.solid) {
      if (block?.key !== grid.key) block = Object.assign(new MovingBlock(area, columns, rows), { key: grid.key });
      block.set(Float32Array.from(now, up));
      view.setShape(grid.key, () => block);
      view.drawShape(tones);
    } else {
      if (image?.width !== columns || image?.height !== rows) image = new Pixels(columns, rows);
      const bytes = new Uint8Array(3 * now.length);
      now.forEach((v, k) => {
        const tone = 3 * Math.round(251 * up(v));
        bytes.set(tones.subarray(tone, tone + 3), 3 * k);
      });
      image.rgb(bytes);
      const [w, d] = [view.width / (columns - 1), view.height / (rows - 1)];
      view.push(-1e4, (c) => image.draw(c, -w / 2, -d / 2, view.width + w, view.height + d, { smooth: true }));
    }
    const line = (level) => contour(now, columns, rows, area, level);
    strokePieces(view, line(1), colors.s1, 2, { lift: -60 });
    strokePieces(view, line(-1), colors.s2, 2, { lift: -60 });
    strokePieces(view, line(0), colors.ink, 3.2, { lift: -50 });
  }

  function draw() {
    view.clear();
    drawLand();
    const pair = atEnd() || !state() ? [] : Array.from(training.pair(state() - 1));
    if (pair.length) view.line([...points[pair[0]], 0], [...points[pair[1]], 0], fade(colors.ink, 0.75), 1.8, { dash: [5, 5], lift: 10 });
    const most = Math.max(1e-9, ...weights);
    const size = Math.max(0.7, Math.min(1, view.scale / 44));
    points.forEach((p, i) => dot(p, colors[SIDES[sides[i]]], size, Math.sqrt(weights[i] / most), pair.includes(i)));
    view.flush();
    drawWeights(pair);
  }

  /** A point. The ring around it is as thick as its weight. */
  function dot(p, color, size, weight, active) {
    const [x, y, z] = view.project([...p, 0]);
    const circle = (c, r, fill) => {
      c.beginPath();
      c.arc(x, y, r * size, 0, 7);
      c.fillStyle = fill;
      c.fill();
    };
    view.dim([...p, 0], () => view.push(z + (weight ? 30 : 20), (c) => {
      if (active) circle(c, 17, fade(colors.ink, 0.22));
      if (weight) circle(c, 8.5 + 4 * weight, colors.ink);
      circle(c, weight ? 7.5 : 6, colors.stage);
      circle(c, weight ? 5.5 : 4.5, color);
    }));
  }

  /** Two bars with a piece for each support vector. Both are always equally long. */
  function drawWeights(pair) {
    bars.clear();
    const { width, height, context: c } = bars;
    const total = (side, all) => all.reduce((sum, w, i) => sum + (sides[i] === side ? w : 0), 0);
    const most = Math.max(1e-9, total(1, atEnd() ? weights : Array.from(training.weights(training.length))), total(1, weights));
    [[1, "Blue"], [-1, "Orange"]].forEach(([side, name], n) => {
      const y = (0.18 + 0.43 * n) * height;
      const deep = 0.25 * height;
      let x = 62;
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = "left";
      c.fillStyle = colors["ink-2"];
      c.fillText(name, 10, y + deep / 2 + 5);
      weights.forEach((w, i) => {
        if (sides[i] !== side || !w) return;
        const long = ((width - 76) * w) / most;
        c.fillStyle = colors[SIDES[side]];
        c.fillRect(x + 0.75, y, Math.max(0.5, long - 1.5), deep);
        if (pair.includes(i) || held?.i === i) {
          c.strokeStyle = colors.ink;
          c.lineWidth = 2;
          c.strokeRect(x + 0.75, y, Math.max(0.5, long - 1.5), deep);
        }
        x += long;
      });
    });
  }

  draggable(view, () => points.map((p, i) => ({
    at: [...p, 0],
    reach: 14,
    move(to) {
      const place = inside(to);
      const moved = Math.hypot(place[0] - p[0], place[1] - p[1]) > 0.02;
      const before = held?.i === i ? held : { i, weight: training.weights(training.length)[i] };
      if (moved) points[i] = place;
      steps.go(shown.length - 1);
      held = before;
      moved ? run() : show();
    },
  })));
  holdStill(view);

  // A click on an empty place adds a point.
  let down = null;
  view.canvas.addEventListener("pointerdown", (e) => (down = view.busy ? null : [e.clientX, e.clientY]));
  view.canvas.addEventListener("pointerup", (e) => {
    if (!down || Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 5 || !view.meets(e)) return;
    const place = view.unproject(e);
    if (place[0] < 0 || place[0] > 12 || place[1] < 0 || place[1] > 8) return;
    points.push(inside(place));
    sides.push(Number(color.value));
    held = null;
    run();
    steps.go(shown.length - 1);
  });

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt * (steps.step < 5 ? 1 : 7));
      if (dirty || view.dirty) sample();
      const moving = glide(dt);
      if (dirty || moving || view.dirty || bars.dirty) draw();
      dirty = view.dirty = bars.dirty = false;
    },
  };
}
