// How a circuit becomes a system of linear equations: one stamp for each part.

import { View } from "../view.js";
import { CIRCUITS, FRAME, build, drawCircuit, valueOf } from "../schematic.js";
import { caption, choice, digits, h, player, stage } from "../ui.js";

// The diode needs several rounds of its own, so its circuit is only in the first demo.
const NAMES = ["divider", "rc", "rlc", "bridge"];
const STEP = 1e-4; // seconds
const NODE = (name) => (name === 0 ? "the ground" : `node ${name}`);

/** What the stamp of a part does, in words. */
function explain({ name, kind, ends }) {
  const [a, b] = ends;
  const both = b === 0
    ? `It lies between node ${a} and the ground, which has no row. So only one cell changes`
    : `It adds this to the cells (${a}, ${a}) and (${b}, ${b}), and subtracts it from (${a}, ${b}) and (${b}, ${a})`;
  if (kind === "R") return `${name} has the conductance 1 / R. ${both}.`;
  if (kind === "C") return `For one short step h, the capacitor ${name} behaves like a resistor with the conductance C / h. ${both}. It is still empty, so the right side stays.`;
  if (kind === "L") return `For one short step h, the coil ${name} behaves like a resistor with L / h ohms. Its current is an unknown of its own, with a row and a column.`;
  return `The current of the source ${name} is an unknown of its own. Its row says: the voltage between ${NODE(a)} and ${NODE(b)} is ${name}.`;
}

export function mount(root, { CircuitLab }) {
  const kind = choice(root, "Circuit", NAMES.map((id) => [id, CIRCUITS[id].name]), "divider", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "The circuit, with the part that is being added"), FRAME);
  const box = h("div", { class: "system" });
  right.append(box, h("p", { class: "units" }, "In volts, milliamperes and millisiemens (1 / kΩ). Step h = 0.1 ms."));
  const steps = player(root, { label: "Part", interval: 1.6, onChange: () => (dirty = true) });
  const say = caption(root);

  let circuit = null;
  let stamps = null;
  let answer = null;
  let names = [];
  let nodes = 0;
  let dirty = true;

  function load() {
    circuit = CIRCUITS[kind.value];
    const { parts } = circuit;
    const lab = build(CircuitLab, parts);
    stamps = lab.stamps(STEP);
    nodes = Math.max(...parts.flatMap((p) => p.ends));
    // The unknowns: all voltages, and the currents of the sources and coils.
    names = [
      ...Array.from({ length: nodes }, (_, i) => `v${i + 1}`),
      ...parts.filter((p) => !"RCD".includes(p.kind)).map((p) => `i(${p.name})`),
    ];
    lab.run(1, STEP, new Uint32Array());
    answer = lab.unknowns();
    lab.free();
    steps.setMax(parts.length + 1, 0);
    dirty = true;
  }

  /** One cell in volts, milliamperes and millisiemens. The first rows are currents. */
  const scaled = (value, row, column) => value * (row < nodes ? 1000 : 1) * (column >= nodes && column < names.length ? 1e-3 : 1);
  const text = (v) => (Math.abs(v) < 1e-12 ? "0" : digits(v, 3).replace("-", "−"));

  function draw() {
    const { parts } = circuit;
    const n = names.length;
    const size = n * (n + 1);
    const step = steps.step;
    const done = step > parts.length;
    const chosen = done ? -1 : step - 1;
    view.clear();
    drawCircuit(view, circuit, parts, { chosen });
    const now = stamps.subarray(size * Math.min(step, parts.length));
    const before = stamps.subarray(size * Math.max(0, step - 1));
    const cell = (row, column) => {
      // The matrix comes first, and then the right side.
      const at = column < n ? row * n + column : n * n + row;
      const changed = !done && step > 0 && now[at] !== before[at];
      return h("td", { class: changed ? "changed" : now[at] === 0 ? "zero" : "" }, text(scaled(now[at], row, column)));
    };
    const rows = names.map((name, row) => h("tr", {},
      ...names.map((_, column) => cell(row, column)),
      h("th", { scope: "row" }, name),
      cell(row, n),
      h("td", { class: "answer", "data-value": `answer-${name}` }, done ? text(row < nodes ? answer[row] : 1000 * answer[row]) : "")));
    box.replaceChildren(h("table", {},
      h("thead", {}, h("tr", {}, ...names.map((name) => h("th", { scope: "col" }, name)), h("th", {}, "×"), h("th", {}, "="), h("th", {}, done ? "Solution" : ""))),
      h("tbody", {}, ...rows)));
    if (step === 0) say("One row for each node: the currents that leave it add up to 0. All cells are still empty.");
    else if (done) say(`Gaussian elimination finds the ${n} unknowns. A negative current in a source means that it gives power.`);
    else say(explain(parts[step - 1]) + (step === 1 ? ` The value is ${valueOf(parts[0])}.` : ""));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
