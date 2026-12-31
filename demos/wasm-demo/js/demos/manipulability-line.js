// The hand passes close to the axis of the waist on a straight line, with and without damping.

import { drawArm, partsOf, rowsOf } from "../arm-parts.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { poseList, up } from "../robot.js";
import { caption, choice, controls, digits, h, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

const SECONDS = 2.4;
const COUNT = 361;
const HEIGHT = 0.72;
const FROM = -0.55;
const MODES = [["none", "No damping", "s2"], ["always", "Always damped", "s1"], ["near", "Damped only near the axis", "s3"]];

export function mount(root, { SerialArm }) {
  const mode = choice(root, "Damping", MODES, "none", () => (dirty = true));
  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div"));
  const view = new View(stage(left, "The hand of an arm moves along a line past the axis of its waist", "tall"), { target: [0, 0.42, 0], fit: [0.85, 0.72], yaw: 0.35, pitch: 0.75 });
  const speeds = new View(stage(right, "Speed of the fastest joint over time", "small"), { flat: true });
  const errors = new View(stage(right, "Distance of the hand from the line over time", "small"), { flat: true });
  errors.canvas.style.marginTop = "0.75rem";
  const bar = controls(root);
  const beside = bar.slider("Distance from the axis", { min: 1, max: 20, value: 2, format: (v) => `${v} cm` }, () => compute());
  const lambda = bar.slider("Damping λ", { min: 0.01, max: 0.3, step: 0.01, value: 0.1, format: (v) => v.toFixed(2) }, () => compute());
  const limit = bar.toggle("The motors manage only 3 rad/s", false, () => compute());
  const say = caption(root);
  const cells = Object.fromEntries(MODES.map(([id]) => [id, [0, 1].map((k) => h("td", { "data-value": `${k ? "error" : "speed"}-${id}` }))]));
  root.append(h("div", { class: "scroll-x" }, h("table", { class: "compare wraps" },
    h("thead", {}, h("tr", {}, h("th", {}, "Way past the axis"), h("th", { scope: "col" }, "Fastest joint"), h("th", { scope: "col" }, "Largest error of the hand"))),
    h("tbody", {}, ...MODES.map(([id, name, color]) => h("tr", {}, h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name), ...cells[id]))))));

  const arm = new SerialArm("elbow");
  const rows = rowsOf(arm);
  let runs = {};
  let time = 0;
  let dirty = true;

  const line = () => [FROM, -beside.value / 100, HEIGHT, -FROM, -beside.value / 100, HEIGHT];

  function compute() {
    const start = arm.reach([Math.PI, 1.9, -1.6], ...line().slice(0, 3), 200);
    for (const [id] of MODES) {
      const flat = arm.drive(start, line(), SECONDS, id === "none" ? 0 : lambda.value, id === "near" ? 0.15 : 0, limit.checked ? 3 : Infinity, COUNT);
      runs[id] = groups(flat, 8).map((m) => ({ positions: m.slice(0, 3), fastest: Math.max(...m.slice(3, 6).map(Math.abs)), error: m[6], hand: null }));
      for (const moment of runs[id]) moment.hand = poseList(arm.frames(moment.positions)).at(-1).slice(0, 3);
      cells[id][0].textContent = `${digits(Math.max(...runs[id].map((m) => m.fastest)), 2)} rad/s`;
      cells[id][1].textContent = `${digits(1000 * Math.max(...runs[id].map((m) => m.error)), 2)} mm`;
    }
    dirty = true;
  }

  const colorOf = Object.fromEntries(MODES.map(([id, , color]) => [id, color]));

  function chart(canvas, of, name, format, least) {
    const top = Math.max(least, ...Object.values(runs).flat().map(of));
    canvas.clear();
    const plot = new Plot(canvas, { x: [0, SECONDS], y: [0, 1.08 * top], box: [52, 24, -12, -22] });
    plot.axes({ y: name, formatX: (v) => `${digits(v)} s`, formatY: format });
    const now = Math.min(COUNT - 1, Math.round((time / SECONDS) * (COUNT - 1)));
    const order = MODES.map(([id]) => id).sort((a, b) => (a === mode.value) - (b === mode.value));
    for (const id of order) {
      const own = id === mode.value;
      plot.line(runs[id].map((m, i) => [(SECONDS * i) / (COUNT - 1), of(m)]), own ? colors[colorOf[id]] : fade(colors[colorOf[id]], 0.55), own ? 3 : 1.6);
    }
    plot.dot([(SECONDS * now) / (COUNT - 1), of(runs[mode.value][now])], 5, colors[colorOf[mode.value]]);
  }

  function draw() {
    const run = runs[mode.value];
    const now = Math.min(COUNT - 1, Math.round((time / SECONDS) * (COUNT - 1)));
    const color = colors[colorOf[mode.value]];
    view.clear();
    view.floor(1, 0.25);
    view.line(up([0, 0, 0]), up([0, 0, 1.05]), colors.muted, 2, { dash: [7, 6] });
    view.text(up([0, 0, 1.05]), "Axis of the waist", { color: colors.muted });
    const ends = line();
    view.line(up(ends.slice(0, 3)), up(ends.slice(3)), colors.ink, 1.5, { dash: [3, 5], lift: 0.5 });
    const { positions } = run[now];
    drawArm(view, partsOf(poseList(arm.frames(positions)), rows, positions), mix(colors.shape, colors.ink, 0.15), { size: 0.05 });
    view.path(run.slice(0, now + 1).filter((_, i) => i % 3 === 0 || i === now).map((m) => up(m.hand)), color, 3, { lift: 1 });
    view.dot(up(run[now].hand), 8, color, { lift: 3 });
    view.flush();
    chart(speeds, (m) => m.fastest, "Fastest joint, rad/s", digits, 1);
    chart(errors, (m) => 1000 * m.error, "Error of the hand, mm", digits, 1);
  }

  function words() {
    if (limit.checked) return mode.value === "none"
      ? "The waist would have to turn faster than it can. All joints slow down together, and the hand falls behind on its line."
      : "With damping, the joints do not need to turn as fast, so the limit of the motors matters less.";
    if (mode.value === "none") return `The hand is always at 0.46 m/s, but to get past the axis, the waist has to make half a turn in the blink of an eye. At ${beside.value} cm it needs ${digits((2 * -FROM) / SECONDS / (beside.value / 100), 2)} rad/s.`;
    if (mode.value === "always") return "The arm makes a compromise between the error of the hand and the speed of its joints. It is calm near the axis, but the hand is a little late all the way.";
    return "Far from the axis there is no damping and no error. It only starts when the shortest axis of the ellipsoid gets shorter than 0.15 m/s for each rad/s.";
  }

  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      time = (time + dt) % (SECONDS + 0.8);
      if (matchMedia("(prefers-reduced-motion: reduce)").matches) time = 0.5 * SECONDS;
      draw();
      say(words());
      dirty = false;
    },
  };
}
