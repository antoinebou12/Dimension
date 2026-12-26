// Five circuits in slow motion, with an oscilloscope.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { CIRCUITS, FRAME, build, drawCircuit, moveCharges, si, valueOf } from "../schematic.js";
import { caption, choice, controls, h, legend, stage } from "../ui.js";

const LENGTH = 5; // seconds on the wall for one width of the chart
const POINTS = 2000; // steps of the simulation for one width of the chart

export function mount(root, { CircuitLab }) {
  const kind = choice(root, "Circuit", Object.entries(CIRCUITS).map(([id, { name }]) => [id, name]), "rlc", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "The circuit. The color of a wire is its voltage, and dots move with the current"), FRAME);
  const scope = new View(stage(right, "The voltages of two nodes over time", "low"), { flat: true });
  const table = h("table", { class: "shares" });
  right.append(table);
  legend(left, [["high", "Positive voltage"], ["shape", "0 volts"], ["low", "Negative voltage"]]);
  const say = caption(root);
  const bar = controls(root);
  const run = bar.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  bar.button("Start again", () => load(false));
  const speed = bar.slider("Speed", { min: 0.2, max: 3, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)}×` });
  const sliders = controls(root);

  let circuit = null;
  let parts = [];
  let lab = null;
  let moved = null;
  let trace = [];
  let [running, wait, read] = [true, 0, 0];
  let dirty = true;

  /** Starts without any charge. `fresh` also takes the first values of the parts again. */
  function load(fresh = true) {
    circuit = CIRCUITS[kind.value];
    if (fresh) {
      parts = circuit.parts.map((p) => ({ ...p }));
      sliders.row.replaceChildren();
      parts.forEach((part, i) => {
        if (!part.choices) return;
        const what = part.turns ?? "value";
        const format = (k) => (part.turns ? si(part.choices[k], "Hz") : valueOf({ ...part, value: part.choices[k] }));
        const name = part.turns ? "Frequency" : part.name;
        sliders.slider(name, { min: 0, max: part.choices.length - 1, value: part.choices.indexOf(part[what]), format }, (k) => {
          part[what] = part.choices[k];
          lab.change(i, part.value, part.frequency ?? 0);
          dirty = true;
        });
      });
    }
    lab?.free();
    lab = build(CircuitLab, parts);
    moved = { parts: parts.map(() => 0), wires: circuit.wires.map(() => 0) };
    trace = [];
    wait = read = 0;
    say(circuit.text);
    advance(1);
    dirty = true;
  }

  /** Runs some steps and keeps the voltages of the last window. */
  function advance(steps) {
    const width = circuit.marks.length + 1;
    const nodes = Uint32Array.from(circuit.marks, (m) => m.node);
    const flat = lab.run(steps, circuit.window / POINTS, nodes);
    for (let i = 0; i < flat.length; i += width) trace.push(flat.subarray(i, i + width));
    if (trace.length > POINTS + 1) trace = trace.slice(-POINTS - 1);
    dirty = true;
  }

  function draw() {
    const [voltages, currents] = [lab.voltages(), lab.currents()];
    view.clear();
    drawCircuit(view, circuit, parts, { voltages, moved });

    scope.clear();
    const now = Math.max(circuit.window, trace.at(-1)?.[0] ?? 0);
    const plot = new Plot(scope, { x: [1000 * (now - circuit.window), 1000 * now], y: circuit.volts, box: [36, 24, -14, -36] });
    plot.axes({ x: "Milliseconds", y: "Volts" });
    plot.clip(() => circuit.marks.forEach((_, k) => {
      plot.line(trace.filter((_, i) => i % 3 === 0 || i === trace.length - 1).map((row) => [1000 * row[0], row[k + 1]]), k ? colors.s2 : colors.s1, k ? 2.5 : 1.5);
    }));
    if (trace.length) circuit.marks.forEach((_, k) => plot.dot([1000 * trace.at(-1)[0], trace.at(-1)[k + 1]], 5, k ? colors.s2 : colors.s1));

    // The numbers change ten times in a second, so that you can read them.
    if (performance.now() - read < 100 && running) return;
    read = performance.now();
    table.replaceChildren(
      h("thead", {}, h("tr", {}, ...["Part", "Value", "Voltage", "Current", "Power"].map((t) => h("th", {}, t)))),
      h("tbody", {}, ...parts.map((part, i) => {
        const volts = voltages[part.ends[0]] - voltages[part.ends[1]];
        return h("tr", {},
          h("th", { scope: "row" }, part.name),
          h("td", {}, valueOf(part)),
          h("td", { "data-value": `volts-${part.name}` }, `${volts.toFixed(2).replace("-", "−")} V`),
          h("td", { "data-value": `amperes-${part.name}` }, si(currents[i], "A")),
          h("td", {}, si(volts * currents[i], "W")));
      })));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) {
        wait += (speed.value * dt * POINTS) / LENGTH;
        const steps = Math.min(200, Math.floor(wait));
        wait = Math.min(1, wait - steps);
        if (steps) advance(steps);
        moveCharges(circuit, moved, lab.currents(), speed.value * dt);
      }
      if (dirty || view.dirty || scope.dirty) draw();
      dirty = view.dirty = scope.dirty = false;
    },
  };
}
