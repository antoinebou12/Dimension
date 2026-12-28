// The same planet moved by four methods, and how wrong its energy gets over many years.

import { View, colors, fade } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";

const METHODS = [
  ["euler", "Explicit Euler", "bad", "Euler"],
  ["symplectic", "Symplectic Euler", "s2", "Symplectic"],
  ["leapfrog", "Leapfrog", "s1", "Leapfrog"],
  ["rk4", "Runge-Kutta 4", "s3", "Runge-Kutta"],
];
const YEARS = 40;
const SEEN = 1.9;

export function mount(root, { orbitRun }) {
  const row = h("div", { class: "quad" });
  root.append(row);
  const lanes = METHODS.map(([id, name, color, short]) => {
    const cell = h("div", {}, h("h3", {}, name));
    row.append(cell);
    const view = new View(stage(cell, `The path of a planet around the sun, with the method: ${name}`, "small"), { flat: true, fit: [SEEN, SEEN] });
    const numbers = readouts(cell, { [`${id}-energy`]: "Energy is wrong by", [`${id}-work`]: "Forces per year" });
    return { id, short, color, view, numbers, path: [], perYear: 1 };
  });
  legend(root, [["ink", "Planet"], ["muted", "The true orbit"]]);
  const bar = controls(root);
  const steps = bar.slider("Steps per year", { min: 40, max: 400, step: 4, value: 100 }, () => build());
  const round = bar.slider("Stretch of the orbit", { min: 0, max: 0.8, step: 0.05, value: 0.4, format: (e) => e.toFixed(2) }, () => build());
  const fair = bar.toggle("Same work for all: long steps for Runge-Kutta", false, () => build());
  bar.button("Start again", () => (year = 0));
  const chart = lineChart(root, {
    title: "Largest error of the energy in each year", x: "Years", y: "Part of the energy", log: true, height: 240,
    format: (v) => (Number.isFinite(v) ? `${Number((100 * v).toPrecision(2))}%` : "–"),
  });

  let year = 0;
  let dirty = true;

  function build() {
    const series = lanes.map((lane) => {
      const cost = lane.id === "rk4" ? 4 : 1;
      lane.perYear = steps.value / (fair.checked ? cost : 1);
      const flat = orbitRun(lane.id, round.value, lane.perYear, YEARS);
      lane.path = Array.from({ length: flat.length / 3 }, (_, i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]]);
      // The steps that start in the picture.
      lane.seen = lane.path.slice(0, -1).flatMap(([x, y], i) => (Math.max(Math.abs(x), Math.abs(y)) < SEEN ? [i] : []));
      lane.numbers.set({ [`${lane.id}-work`]: lane.perYear * cost });
      const points = Array.from({ length: YEARS }, (_, y) => {
        const part = lane.path.slice(y * lane.perYear, (y + 1) * lane.perYear + 1);
        return [y + 1, Math.max(...part.map((p) => Math.abs(p[2])))];
      });
      return { name: lane.short, color: lane.color, points };
    });
    chart.update({ series });
    dirty = true;
  }

  function draw({ view, path, seen, perYear, color, id, numbers }) {
    const now = Math.min(path.length - 1, Math.floor(year * perYear));
    const e = round.value;
    view.clear();
    const oval = Array.from({ length: 97 }, (_, i) => {
      const angle = (i * Math.PI) / 48;
      return [Math.cos(angle) - e, Math.sqrt(1 - e * e) * Math.sin(angle), 0];
    });
    view.path(oval, colors.muted, 1.5, { dash: [4, 4], lift: -2 });
    // Older years fade away. Only years in the picture count, so the path of a lost planet stays.
    const trail = seen.filter((i) => i < now).slice(-6 * perYear);
    trail.forEach((i, k) => {
      const age = (trail.length - k) / (6 * perYear);
      view.line([path[i][0], path[i][1], 0], [path[i + 1][0], path[i + 1][1], 0], fade(colors[color], 1 - 0.85 * age), 2, { lift: -1 });
    });
    view.dot([0, 0, 0], 8, colors.s2, { lift: 2 });
    view.dot([path[now][0], path[now][1], 0], 5, colors.ink, { lift: 3 });
    view.flush();
    const worst = 100 * Math.abs(path[now][2]);
    numbers.set({ [`${id}-energy`]: `${worst < 0.0001 ? "0.0000" : Number(worst.toPrecision(2))}%` });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (year < YEARS) {
        year = Math.min(YEARS, year + dt);
        chart.update({ marker: Math.max(1, year) });
        dirty = true;
      }
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      lanes.forEach(draw);
      lanes.forEach(({ view }) => (view.dirty = false));
      dirty = false;
    },
  };
}
