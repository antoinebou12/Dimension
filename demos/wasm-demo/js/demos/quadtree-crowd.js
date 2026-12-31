// Discs that bump into each other. All pairs against a quadtree, with the time that each one takes.

import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";

const WAYS = { all: ["All pairs", "s2"], tree: ["Quadtree", "s1"], loose: ["Loose", "s3"] };
const NOTES = {
  all: "Every disc is compared to every other one. Twice as many discs are four times the work.",
  tree: "A disc on a line between two cells stays in the large cell above, and all discs below have to test it.",
  loose: "Each cell is twice as wide as its part of the map. So every disc goes down to a cell of its own size, even on a line.",
};
const COUNTS = [100, 200, 400, 800, 1600, 3200, 6400];
/** The slider moves in even steps from a hundred to ten thousand. */
const amount = (v) => Math.round(100 * 100 ** (v / 20) / 10) * 10;
const thousands = (n) => String(n).replace(/\B(?=(\d{3})+$)/g, "\u202f");

export function mount(root, { QuadtreeCrowd }) {
  const way = choice(root, "Search", Object.entries(WAYS).map(([id, [name]]) => [id, id === "loose" ? "Loose quadtree" : name]), "loose", (id) => {
    crowd.setSearch(id);
    watch = new Stopwatch();
  });
  const split = h("div", { class: "main-side even" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const canvas = stage(left, "A square full of discs that bounce off each other. Move over them to push them away", "square paint");
  legend(left, [["s1", "Disc"], ["s2", "Touches another one"]]);
  const numbers = readouts(right, { tests: "Tests", pairs: "Boxes that touch", time: "Time", jumps: "Discs that change their cell" });
  const say = caption(right);
  const bar = controls(right);
  const count = bar.slider("Discs", { min: 0, max: 20, value: 13, format: (v) => thousands(amount(v)) }, () => start());
  const lines = bar.toggle("Show the cells", true);
  const chart = lineChart(right, { title: "Tests for each number of discs", x: "Discs", y: "Tests", log: true, height: 230, format: (v) => (v >= 1e6 ? `${digits(v / 1e6, 2)} million` : thousands(Math.round(v))) });

  const view = new View(canvas, { flat: true, target: [0.5, 0.5, 0], fit: [0.505, 0.505] });
  const hand = [-1, -1];
  let crowd;
  let watch = new Stopwatch();
  canvas.addEventListener("pointermove", (e) => hand.splice(0, 2, ...view.unproject(e)));
  for (const name of ["pointerleave", "pointercancel"]) canvas.addEventListener(name, () => hand.splice(0, 2, -1, -1));

  function start() {
    crowd?.free();
    crowd = new QuadtreeCrowd(amount(count.value), way.value);
    watch = new Stopwatch();
    chart.update({ marker: amount(count.value) });
  }

  // One measurement per picture, so that nothing waits for the chart.
  const plan = COUNTS.flatMap((n) => ["tree", "loose"].map((id) => [id, n]));
  const points = { all: COUNTS.map((n) => [n, (n * (n - 1)) / 2]), tree: [], loose: [] };
  function measure() {
    const [id, n] = plan.shift();
    const sample = new QuadtreeCrowd(n, id);
    points[id].push([n, sample.tests]);
    sample.free();
    if (!plan.length) chart.update({ series: Object.entries(WAYS).map(([id, [name, color]]) => ({ name, color, points: points[id] })), marker: amount(count.value) });
  }

  function draw() {
    const { context: c, scale } = view;
    const px = (x) => view.width / 2 + (x - 0.5) * scale;
    const py = (y) => view.height / 2 - (y - 0.5) * scale;
    view.clear();
    if (lines.checked) {
      const cells = crowd.cells();
      c.beginPath();
      for (let i = 0; i < cells.length; i += 4) c.rect(px(cells[i]), py(cells[i + 3]), (cells[i + 2] - cells[i]) * scale, (cells[i + 3] - cells[i + 1]) * scale);
      c.strokeStyle = mix(colors.stage, colors.ink, 0.22);
      c.lineWidth = 1;
      c.stroke();
    }
    const discs = crowd.discs();
    for (const touching of [0, 1]) {
      c.beginPath();
      for (let i = 0; i < discs.length; i += 4) {
        if (discs[i + 3] !== touching) continue;
        const [x, y, r] = [px(discs[i]), py(discs[i + 1]), discs[i + 2] * scale];
        c.moveTo(x + r, y);
        c.arc(x, y, r, 0, 2 * Math.PI);
      }
      c.fillStyle = touching ? colors.s2 : mix(colors.s1, colors.stage, 0.25);
      c.fill();
    }
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.5;
    c.strokeRect(px(0), py(1), scale, scale);
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      if (plan.length) measure();
      watch.run(() => crowd.advance(Math.min(dt, 1 / 30), ...hand));
      draw();
      numbers.set({
        tests: thousands(crowd.tests),
        pairs: thousands(crowd.pairs),
        time: `${watch.value.toFixed(watch.value < 10 ? 1 : 0)} ms`,
        jumps: way.value === "all" ? "–" : thousands(crowd.jumps),
      });
      say(NOTES[way.value]);
    },
  };
}
