// The two sides of a sheet want to move to a new place, one after the other or both together.

import { View, colors, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, h, stage } from "../ui.js";

const CELL = 0.1, YOUNG = 6e4, DENSITY = 400, STEP = 1 / 240;
const MOST = 30;

/** Share of the way that the slower side has gone after each sweep, one side after the other. */
function alone(thickness) {
  const area = CELL * CELL;
  const inertia = (0.5 * DENSITY * area * thickness) / STEP ** 2;
  const hold = (YOUNG * area) / thickness;
  const way = [0];
  let [front, back] = [0, 0];
  for (let k = 0; k < MOST; k++) {
    front = (inertia + hold * back) / (inertia + hold);
    back = (inertia + hold * front) / (inertia + hold);
    way.push(Math.min(front, back));
  }
  return way;
}

export function mount(root) {
  const view = new View(stage(root, "A sheet from the side. The dashed line is where it should be after this step.", "low"), { flat: true, orbit: false });
  const say = caption(root);
  const bar = controls(root);
  const thick = bar.slider("Thickness", { min: 5, max: 100, value: 10, format: (v) => `${v} mm` }, () => update());
  const sweeps = bar.slider("Sweeps", { min: 1, max: MOST, value: 2 }, () => update());
  const chart = root.appendChild(h("div"));
  const curve = lineChart(chart, { title: "Share of the way after each sweep", x: "Sweeps", y: "Way (%)" });
  let way = [];

  function update() {
    way = alone(thick.value / 1000);
    curve.update({
      marker: sweeps.value,
      series: [
        { name: "One side at a time", color: "s2", points: way.map((w, k) => [k, 100 * w]) },
        { name: "Both sides together", color: "s1", points: way.map((_, k) => [k, k ? 100 : 0]) },
      ],
    });
    const done = 100 * way[sweeps.value];
    const share = done < 99.5 ? done.toFixed(0) : "100";
    root.dataset.done = share;
    say(`One side at a time, each side is held back by the other one: after ${sweeps.value} ${sweeps.value === 1 ? "sweep" : "sweeps"} the sheet has gone ${share} % of the way. Together, one sweep is enough.`);
    draw();
  }

  function sheet(c, y, high, share, color, name, [from, to], thickness) {
    const x = from + share * (to - from);
    c.setLineDash([5, 5]);
    c.strokeStyle = colors.muted;
    c.strokeRect(to - thickness / 2, y, thickness, high);
    c.setLineDash([]);
    c.fillStyle = fade(color, 0.3);
    c.fillRect(x - thickness / 2, y, thickness, high);
    c.fillStyle = color;
    for (let k = 0; k < 4; k++) {
      for (const side of [-1, 1]) {
        c.beginPath();
        c.arc(x + (side * thickness) / 2, y + ((k + 0.5) * high) / 4, 4, 0, 2 * Math.PI);
        c.fill();
      }
    }
    c.fillStyle = colors.ink;
    c.fillText(name, 12, y + 14);
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    c.font = "13px system-ui, sans-serif";
    c.textBaseline = "middle";
    const high = height / 2 - 24;
    const ends = [Math.max(170, 0.3 * width), 0.88 * width];
    const thickness = 10 + 0.5 * thick.value;
    sheet(c, 12, high, way[sweeps.value], colors.s2, "One side at a time", ends, thickness);
    sheet(c, height / 2 + 12, high, 1, colors.s1, "Both sides together", ends, thickness);
  }

  update();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty) return;
      draw();
      view.dirty = false;
    },
  };
}
