// The corners of a polygon move until its picture looks like the target.

import { lineChart } from "../chart.js";
import { groups } from "../fields.js";
import { Pixels, divergingTable } from "../pixels.js";
import { View, colors, draggable, rgb } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

const SIDE = 40;
const [STEPS, RATE, BUDGET] = [400, 0.2, 6];
const round = (count, far, [x, y], from = -0.25) => Array.from({ length: count }, (_, i) => {
  const a = 2 * Math.PI * (from + i / count);
  const r = typeof far === "number" ? far : far[i % far.length];
  return [x + r * Math.cos(a), y + r * Math.sin(a)];
});
/** The target, and the first shape with as many corners. */
const EXAMPLES = {
  star: ["Star", round(10, [16, 7], [20, 21]), round(10, 8, [20, 21])],
  arrow: ["Arrow", [[5, 15], [21, 15], [21, 6], [35, 20], [21, 34], [21, 25], [5, 25]], round(7, 8, [18, 20], 0.6)],
  big: ["Star, from outside", round(10, [16, 7], [20, 21]), round(10, 18, [20, 20], 0)],
  far: ["Too far away", [[25, 25], [37, 27], [28, 37]], [[4, 4], [14, 5], [6, 14]]],
};

export function mount(root, { OutlineSearch, outlinePicture }) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, [name]]) => [id, name]), "star", () => restart());
  const row = h("div", { class: "pair" });
  root.append(row);
  const cell = (title, label) => {
    const box = h("div", {}, h("h3", {}, title));
    row.append(box);
    return new View(stage(box, label, "square"), { flat: true, target: [SIDE / 2, -SIDE / 2, 0], fit: [SIDE / 2, SIDE / 2] });
  };
  const view = cell("The picture of the shape", "The shape on its pixels, with an arrow at each corner. Drag a corner to change the shape.");
  const off = cell("Compared with the target", "Where the shape covers too much and where too little");
  legend(root, [["s1", "The shape"], ["s3", "The target"], ["s2", "Where the corners want to go"], ["high", "Too much"], ["low", "Too little"]]);
  const say = caption(root);
  const bar = controls(root);
  const play = bar.button("Pause", () => run(!playing));
  play.classList.add("play");
  bar.button("Start again", () => restart());
  const method = bar.select("Slopes from", [["edges", "Points on the edges"], ["soft", "Soft edges"], ["hard", "Hard pixels"]], "edges", () => restart());
  const blur = bar.slider("Blur of soft edges", { min: 0.2, max: 5, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)} pixels` }, () => restart());
  const probes = bar.slider("Points on each edge", { min: 1, max: 50, value: 8 }, () => restart());
  const chart = lineChart(root, { title: "Difference between exact pictures", x: "Step", y: "Difference", height: 210 });
  const numbers = readouts(root, { step: "Steps", off: "Difference now", first: "Difference at the start" });

  const [now, error] = [new Pixels(SIDE, SIDE), new Pixels(SIDE, SIDE)];
  let search = null;
  let target = [];
  let points = [];
  let before = [];
  let playing = false;
  let dirty = true;

  function run(on) {
    playing = on;
    play.textContent = on ? "Pause" : "Play";
    if (on && points.length > STEPS) restart();
  }

  function restart() {
    if (points.length > 20) before = points;
    begin(EXAMPLES[example.value][2]);
    run(true);
  }

  function begin(start) {
    blur.input.disabled = method.value !== "soft";
    probes.input.disabled = method.value !== "edges";
    target = outlinePicture(new Float64Array(EXAMPLES[example.value][1].flat()), SIDE, "edges", 1);
    search?.free();
    search = new OutlineSearch(new Float64Array(start.flat()), target, SIDE, method.value, blur.value, probes.value);
    points = [[0, search.step(0)]];
    dirty = true;
  }

  /** How different the soft picture of a shape is from the target. */
  const looks = (shape) => outlinePicture(new Float64Array(shape.flat()), SIDE, "soft", blur.value).reduce((sum, v, i) => sum + (v - target[i]) ** 2, 0);

  const corners = () => groups(search.shape(), 2);
  draggable(view, () => corners().map(([x, y], i) => ({
    at: [x, -y, 0],
    reach: 22,
    move: ([a, b]) => {
      const shape = corners();
      shape[i] = [Math.max(0, Math.min(SIDE, a)), Math.max(0, Math.min(SIDE, -b))];
      run(false);
      begin(shape);
    },
  })));

  function draw() {
    const shape = corners();
    const picture = outlinePicture(search.shape(), SIDE, method.value, blur.value);
    const [low, high] = [rgb(colors.stage), rgb(colors.s1)];
    now.paint((i) => low.map((v, k) => Math.round(v + 0.75 * picture[i] * (high[k] - v))));
    const color = divergingTable();
    error.paint((i) => color(picture[i] - target[i]));
    const place = ([x, y]) => [x, -y, 0];
    const goal = EXAMPLES[example.value][1].map(place);
    for (const [one, image] of [[view, now], [off, error]]) {
      one.clear();
      image.fit(one);
      one.polygon(goal, { stroke: colors.s3, width: 2 });
      one.polygon(shape.map(place), { stroke: one === view ? colors.s1 : colors.ink, width: 2 });
    }
    const pulls = groups(search.pulls(), 2);
    const most = Math.max(4, ...pulls.map((p) => Math.hypot(...p)));
    shape.forEach((corner, i) => {
      view.dot(place(corner), 5, colors.s1, { lift: 1 });
      view.arrow(place(corner), [(6 * pulls[i][0]) / most, (-6 * pulls[i][1]) / most, 0], colors.s2, 2.2, 2);
    });
    view.flush();
    off.flush();

    const last = points.at(-1)[1];
    const start = points[0][1];
    const over = points.length > STEPS;
    numbers.set({ step: `${points.length - 1} of ${STEPS}`, off: last < 1e-6 ? "< 0.000001" : digits(last, 2), first: digits(start, 3) });
    chart.update({ series: [...(before.length ? [{ name: "The run before", quiet: true, points: before }] : []), { name: "This run", color: "s1", points }] });
    say(method.value === "hard" ? "With hard pixels, every slope is 0. The corners stay where they are, however long you wait."
      : last < 0.02 * start ? (method.value === "soft" ? "The shape is close to the target. A small difference stays, because soft and sharp edges do not look the same." : "The shape has found the target.")
        : !over ? "Each edge moves out where the picture is too dark, and in where it is too bright. A corner feels both of its edges."
          : method.value === "soft" && looks(shape) < looks(EXAMPLES[example.value][1]) ? "The search is over. The blurred picture of this shape is closer to the target than the blurred picture of the target itself, so the corners stop in the wrong places."
          : example.value === "far" ? "The shape does not touch the target. It only sees that it covers pixels that should be empty, so it shrinks until nothing is left. Nothing tells it to go to the other corner."
            : "The search has stopped in a local minimum: each small move makes the picture worse, but a better shape exists.");
  }

  restart();
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) run(false);
  return {
    redraw: () => (dirty = true),
    frame() {
      const start = performance.now();
      // Not more than two steps in each frame, so that you can follow the corners.
      for (let i = 0; playing && i < 2 && performance.now() - start < BUDGET; i++) {
        points.push([points.length, search.step(RATE)]);
        dirty = true;
        if (points.length > STEPS) run(false);
      }
      if (dirty || view.dirty || off.dirty) draw();
      dirty = view.dirty = off.dirty = false;
    },
  };
}
