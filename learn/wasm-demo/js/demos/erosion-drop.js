// The way of a single drop on a map, with what it carries and what it could carry.

import { View, colors } from "../view.js";
import { Pixels } from "../pixels.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";
import { landColor } from "../land.js";

const SIZE = 96;
const FIELDS = 5;

export function mount(root, { ErosionLab }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A map of the mountain from above. Click to let a drop fall, or move the ring with the arrow keys and press space.", "tall");
  canvas.tabIndex = 0;
  canvas.style.cursor = "crosshair";
  const chart = lineChart(right, { title: "Earth in the drop", x: "Step", y: "Earth", height: 210 });
  const numbers = readouts(right, { steps: "Steps", down: "Way down", load: "Most earth in it" });
  right.append(h("p", { class: "units" }, "1000 would be a column as high as the mountain, one square wide."));
  const say = caption(right);
  const bar = controls(root);
  bar.button("Rain with 10,000 drops", () => {
    lab.rain(10_000);
    paint();
    fall(start);
  });
  bar.button("Before the rain", () => fresh(0));
  const view = new View(canvas, { flat: true });
  const map = new Pixels(SIZE, SIZE);
  let lab = null;
  let start = [44, 40];
  let way = [];
  /** How many steps of the way are on the screen. */
  let shown = 0;
  let dirty = true;

  function fresh(drops) {
    lab?.free();
    lab = new ErosionLab("layers", SIZE, 3);
    lab.set(4, 0.01, 0.05);
    lab.rain(drops);
    paint();
    fall(start);
  }

  function paint() {
    const heights = lab.heights();
    const at = (x, y) => heights[Math.min(SIZE - 1, y) * SIZE + Math.min(SIZE - 1, x)];
    map.paint((i) => {
      const [x, y] = [i % SIZE, Math.floor(i / SIZE)];
      // Light from the upper left.
      const lit = Math.max(0.35, Math.min(1.5, 1 + 14 * (at(x + 1, y) - at(x, y) + at(x, y + 1) - at(x, y))));
      return landColor(0.46 + 0.5 * at(x, y)).map((v) => Math.min(255, v * lit));
    });
    dirty = true;
  }

  function fall(from) {
    start = from.map((k) => Math.max(0, Math.min(SIZE - 1.01, k)));
    const flat = lab.follow(...start);
    way = Array.from({ length: flat.length / FIELDS }, (_, i) => Array.from(flat.subarray(FIELDS * i, FIELDS * (i + 1))));
    shown = matchMedia("(prefers-reduced-motion: reduce)").matches ? way.length : 0;
    const line = (k) => way.map((step, i) => [i + 1, 1000 * step[k]]);
    if (way.length > 1) chart.update({ series: [{ name: "could carry", color: "s1", points: line(4) }, { name: "carries", color: "s2", points: line(3) }] });
    const loads = way.map((step) => step[3]);
    numbers.set({
      steps: way.length,
      down: way.length ? `${digits(100 * (way[0][2] - way.at(-1)[2]), 2)} % of the height` : "–",
      load: digits(1000 * Math.max(0, ...loads), 2),
    });
    const edge = way.length && way.at(-1).slice(0, 2).some((k) => k < 1.01 || k > SIZE - 2.01);
    say(!way.length ? "The ground is flat here, so the drop stays where it is."
      : edge ? "The drop left the map and took its earth along."
        : way.length < 60 ? "The drop ended in a hollow and left all of its earth there."
          : "The drop has made all of its steps and leaves the rest of its earth here.");
    dirty = true;
  }

  const layout = () => {
    const side = Math.min(view.width, view.height) / (SIZE - 1);
    return { side, x: (view.width - side * (SIZE - 1)) / 2, y: (view.height - side * (SIZE - 1)) / 2 };
  };
  canvas.addEventListener("click", (e) => {
    const box = canvas.getBoundingClientRect();
    const { side, x, y } = layout();
    fall([(e.clientX - box.left - x) / side, (e.clientY - box.top - y) / side]);
  });
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-2, 0], ArrowRight: [2, 0], ArrowUp: [0, -2], ArrowDown: [0, 2], " ": [0, 0] }[e.key];
    if (!by) return;
    e.preventDefault();
    fall(start.map((k, i) => k + by[i]));
  });

  function draw() {
    const c = view.context;
    const { side, x, y } = layout();
    view.clear();
    map.draw(c, x - side / 2, y - side / 2, side * SIZE, side * SIZE, { smooth: true });
    const place = ([column, row]) => [x + side * column, y + side * row];
    const most = Math.max(1e-9, ...way.map((step) => step[3]));
    const steps = way.slice(0, Math.floor(shown));
    for (const [color, extra] of [["#ffffff", 3], [colors.s1, 0]]) {
      c.lineCap = "round";
      c.strokeStyle = color;
      steps.slice(1).forEach((step, i) => {
        c.beginPath();
        c.moveTo(...place(steps[i]));
        c.lineTo(...place(step));
        // The line is as wide as the drop is full.
        c.lineWidth = 2 + 5 * (step[3] / most) + extra;
        c.stroke();
      });
    }
    c.beginPath();
    c.arc(...place(start), 7, 0, 7);
    c.strokeStyle = colors.s2;
    c.lineWidth = 3;
    c.stroke();
    chart.update({ marker: steps.length && steps.length < way.length ? steps.length : null });
  }

  fresh(10_000);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (shown < way.length) {
        shown = Math.min(way.length, shown + 30 * dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
