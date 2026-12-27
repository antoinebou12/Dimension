// A small program, line by line: forward the values, and backward the slopes.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, digits, h, player, stage } from "../ui.js";

const PROGRAMS = {
  product: { name: "x · y + sin x", inputs: [["x", { min: -3, max: 3, step: 0.1, value: 2 }], ["y", { min: -3, max: 3, step: 0.1, value: 3 }]] },
  spring: {
    name: "A spring, three steps",
    inputs: [["Stiffness k", { min: 0, max: 20, step: 0.5, value: 4 }], ["Place x", { min: -2, max: 2, step: 0.1, value: 1 }], ["Speed v", { min: -2, max: 2, step: 0.1, value: 0.5 }]],
  },
};
/** Where the lines stand in the picture, from 0 to 1. The spring repeats its places in each step. */
const PLACES = {
  product: [[0.08, 0.25], [0.08, 0.78], [0.45, 0.62], [0.45, 0.2], [0.85, 0.4]],
  spring: [
    [0.05, 0.12], [0.05, 0.88], [0.05, 0.5],
    ...[0, 1, 2].flatMap((s) => [[0.02, 0.3], [0.075, 0.3], [0.13, 0.5], [0.185, 0.7], [0.24, 0.88]].map(([x, y]) => [0.12 + 0.27 * s + x, y])),
    [0.97, 0.88],
  ],
};
const text = (v) => digits(Math.abs(v) < 1e-12 ? 0 : v, 3).replace("-", "−");

export function mount(root, { TapeLesson }) {
  const program = choice(root, "Program", Object.entries(PROGRAMS).map(([id, { name }]) => [id, name]), "product", () => load());
  const canvas = stage(root, "The lines of the program as dots, with a line to each input. A larger dot has a larger slope.", "low");
  const steps = player(root, { label: "Step", onChange: () => show(), interval: 1.4 });
  const say = caption(root);
  const row = h("div", {});
  root.append(row);
  const table = h("table", { class: "compare" });
  root.append(h("div", { class: "scroll-x" }, table));
  const view = new View(canvas, { flat: true, orbit: false });
  let lesson = null;
  let sliders = [];
  let [names, lines] = [[], []];
  /** Which line the step looks at, and whether the slopes are on their way back. */
  let [active, back] = [0, false];
  let slopes = [];

  function load() {
    row.replaceChildren();
    const bar = controls(row);
    sliders = PROGRAMS[program.value].inputs.map(([label, options]) => bar.slider(label, options, () => calculate(false)));
    calculate(true);
  }

  function calculate(fresh) {
    lesson?.free();
    lesson = new TapeLesson(program.value, new Float64Array(sliders.map((s) => s.value)));
    names = lesson.names();
    const flat = lesson.lines();
    lines = names.map((name, i) => {
      const [value, a, b, da, db] = flat.subarray(5 * i, 5 * i + 5);
      // An input that is missing points to the line itself.
      return { name, value, from: [[a, da], [b, db]].filter(([k]) => k !== i) };
    });
    if (fresh) steps.restart();
    steps.setMax(2 * (lines.length - lesson.inputs) + 1);
  }

  /** Name of a line with its number, because names repeat. */
  const called = (i) => `line ${i + 1} (${names[i]})`;

  function show() {
    if (!lesson) return;
    const { inputs } = lesson;
    const own = lines.length - inputs;
    back = steps.step > own;
    const done = Math.max(0, steps.step - own - 1);
    active = back ? (done ? lines.length - done : lines.length - 1) : inputs + steps.step - 1;
    slopes = back ? lesson.slopes(done) : [];
    view.dirty = true;
    fill();
    const line = lines[active];
    if (!steps.step) say("The tape starts with the inputs. Each operation will write one line.");
    else if (!back) {
      const parts = line.from.map(([i, d]) => `${text(d)} for ${called(i)}`).join(" and ");
      say(`Forward: line ${active + 1} is ${names[active]} = ${text(line.value)}. If an input of this line moves a little, the line moves by this factor: ${parts}. The tape keeps ${line.from.length > 1 ? "both numbers" : "this number"}.`);
    } else if (!done) say(`Now backward. The question is how the last line changes, so its own slope is 1. All others start at 0.`);
    else {
      const parts = line.from.map(([i, d]) => `${text(slopes[active])} · ${text(d)} = ${text(slopes[active] * d)} to ${called(i)}`).join(", and ");
      const end = done === own ? ` The pass is over, and every input has its slope: ${Array.from({ length: inputs }, (_, i) => `${text(slopes[i])} for ${names[i]}`).join(", ")}.` : "";
      say(`Backward: line ${active + 1} has the slope ${text(slopes[active])}. It adds ${parts}.${end}`);
    }
  }

  function fill() {
    const until = back ? lines.length : lesson.inputs + steps.step;
    const cell = (value) => h("td", {}, value);
    table.replaceChildren(
      h("thead", {}, h("tr", {}, ...["Line", "Value", "Comes from", "Its own slopes", "Slope of the result"].map((t) => h("th", {}, t)))),
      h("tbody", {}, ...lines.map(({ name, value, from }, i) => {
        const known = i < until;
        const slope = back && (slopes[i] || i >= active) ? text(slopes[i]) : "";
        const current = i === active && steps.step > 0;
        return h("tr", { "aria-current": current ? "true" : null },
          h("th", {}, `${i + 1}  ${name}`),
          cell(known ? text(value) : ""),
          cell(!from.length ? "input" : from.map(([k]) => k + 1).join(", ")),
          cell(known ? from.map(([, d]) => text(d)).join(", ") : ""),
          cell(slope));
      })));
  }

  function draw() {
    view.clear();
    const c = view.context;
    const pad = 26;
    const place = PLACES[program.value].map(([x, y]) => [pad + x * (view.width - 2 * pad), pad + y * (view.height - 2 * pad)]);
    const until = back ? lines.length : lesson.inputs + steps.step;
    lines.forEach(({ from }, i) => {
      for (const [k] of from) {
        const on = i === active && steps.step > 0;
        c.beginPath();
        c.moveTo(...place[k]);
        c.lineTo(...place[i]);
        c.strokeStyle = on ? colors.s2 : fade(colors.muted, i < until ? 0.7 : 0.25);
        c.lineWidth = on ? 3 : 1.5;
        c.stroke();
      }
    });
    const most = Math.max(1e-9, ...slopes.map(Math.abs));
    const narrow = view.width < 560 && lines.length > 6;
    lines.forEach(({ name, value }, i) => {
      const [x, y] = place[i];
      const known = i < until;
      const slope = back ? slopes[i] : 0;
      const radius = back ? 4 + 9 * Math.sqrt(Math.abs(slope) / most) : 6;
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
      c.fillStyle = back ? (slope ? (slope > 0 ? colors.s1 : colors.low) : mix(colors.stage, colors.muted, 0.5)) : known ? colors.s1 : mix(colors.stage, colors.muted, 0.35);
      c.fill();
      if (i === active && steps.step) {
        c.strokeStyle = colors.s2;
        c.lineWidth = 3;
        c.stroke();
      }
      if (narrow && name.length > 2 && i !== active) return;
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = "center";
      c.lineWidth = 4;
      c.lineJoin = "round";
      c.strokeStyle = colors.stage;
      const number = back ? slope : value;
      const label = lines.length > 6 ? name : `${name}${known ? `: ${text(number)}` : ""}`;
      const up = y - radius - 7;
      c.strokeText(label, x, up);
      c.fillStyle = colors.ink;
      c.fillText(label, x, up);
    });
  }

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
