// Three bodies, twice: the second time, one of them starts a hair beside its place.

import { View, colors, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";

/** Name, time, pictures, middle and size of the view. */
const STARTS = {
  eight: ["Figure eight", 38, 1200, [0, 0], [1.35, 0.6]],
  triangle: ["Triangle 3, 4, 5", 66, 1500, [0, 0], [5.6, 4.6]],
};
const TRAIL = 90;

export function mount(root, { threeBodies }) {
  const start = choice(root, "Start", Object.entries(STARTS).map(([id, [name]]) => [id, name]), "triangle", () => solve(true));
  const row = h("div", { class: "main-side" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const view = new View(stage(left, "Three bodies that pull each other, with the last part of their ways. The rings are the second try.", "tall"), { flat: true });
  const chart = lineChart(right, { title: "Distance between both tries", x: "Time", y: "Length", log: true, height: 230, format: (v) => (v ? v.toExponential(0) : "0") });
  const numbers = readouts(right, { first: "At the start", now: "Now", times: "Grew" });
  const steps = player(root, { label: "Picture", interval: 0.016, onChange: () => (dirty = true) });
  const say = caption(root);
  legend(root, [["s1", "First body"], ["s2", "Second body"], ["s3", "Third body"], ["muted", "Rings: the second try"]]);
  const bar = controls(root);
  const nudge = bar.slider("Move the first body by", { min: -9, max: -2, value: -6, format: (v) => `1 / ${(10 ** -v).toLocaleString("en-US")}` }, () => solve(false));
  let [a, b] = [[], []];
  let apart = [];
  let dirty = true;

  function solve(fresh) {
    const [, time, frames, middle, fit] = STARTS[start.value];
    a = threeBodies(start.value, 0, time, frames);
    b = threeBodies(start.value, 10 ** nudge.value, time, frames);
    apart = Array.from({ length: frames + 1 }, (_, f) => {
      let most = 0;
      for (let k = 6 * f; k < 6 * f + 6; k += 2) most = Math.max(most, Math.hypot(a[k] - b[k], a[k + 1] - b[k + 1]));
      return most;
    });
    const points = apart.map((d, f) => [(f * time) / frames, d]).filter((_, f) => f % 5 === 0);
    chart.update({ series: [{ name: "Apart", color: "s1", points }] });
    view.target = [...middle, 0];
    view.fit = fit;
    view.resize();
    if (fresh) steps.restart();
    steps.setMax(frames);
    dirty = true;
  }

  function draw() {
    const [, time, frames] = STARTS[start.value];
    const now = steps.step;
    const at = (all, f, i) => [all[6 * f + 2 * i], all[6 * f + 2 * i + 1], 0];
    const names = [colors.s1, colors.s2, colors.s3];
    view.clear();
    for (let i = 0; i < 3; i++) {
      const trail = [];
      for (let f = Math.max(0, now - TRAIL); f <= now; f++) trail.push(at(a, f, i));
      if (trail.length > 1) view.path(trail, fade(names[i], 0.5), 2, { lift: -2 });
      view.dot(at(a, now, i), 7 + (start.value === "triangle" ? i : 0), names[i], { lift: 2 });
      const [x, y] = view.project(at(b, now, i));
      view.push(-5, (c) => {
        c.beginPath();
        c.arc(x, y, 12, 0, 7);
        c.strokeStyle = names[i];
        c.lineWidth = 2;
        c.stroke();
      });
    }
    view.flush();
    chart.update({ marker: now ? (now * time) / frames : null });
    const [before, d] = [10 ** nudge.value, apart[now]];
    numbers.set({ first: digits(before, 2), now: digits(d, 2), times: `${digits(d / before, 2)} ×` });
    say(d > 0.3 ? "Now both tries have nothing to do with each other. Nobody can tell which one is right without knowing the start better."
      : d > 100 * before ? "The difference grows with every close pass, but you cannot see it yet."
        : "Both tries look the same.");
  }

  solve(true);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
