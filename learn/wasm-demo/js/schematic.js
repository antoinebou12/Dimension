// A few electric circuits, and how to draw them: symbols, voltages as colors, and moving charges.

import { colors, fade, mix } from "./view.js";
import { label } from "./plot.js";
import { digits } from "./ui.js";

const UNITS = { V: "V", "~": "V", _: "V", R: "Ω", C: "F", L: "H", D: "" };
const PREFIXES = [[1e6, "M"], [1e3, "k"], [1, ""], [1e-3, "m"], [1e-6, "µ"], [1e-9, "n"]];

/** A number with a prefix, like 2.2 kΩ. */
export function si(value, unit) {
  const size = Math.abs(value);
  if (size < 1e-9) return `0 ${unit}`;
  const [factor, prefix] = PREFIXES.find(([f]) => size >= 0.9995 * f) ?? PREFIXES.at(-1);
  return `${digits(value / factor, 3)} ${prefix}${unit}`.replace("-", "−");
}

const ohms = [100, 220, 470, 1000, 2200, 4700, 10_000];
const farads = [1e-7, 2.2e-7, 4.7e-7, 1e-6, 2.2e-6, 4.7e-6, 1e-5];

// The kinds of parts: V battery, ~ sine, _ square wave, R resistor, C capacitor, L coil, D diode.
// `ends` are the two nodes, `line` says where the part is, and `choices` are the values of its
// slider. Each wire belongs to a node and carries the currents of the parts in `flow`.
export const CIRCUITS = {
  divider: {
    name: "Voltage divider",
    text: "The same current goes through both resistors, so the larger one gets more of the voltage. In the middle, you have U · R2 / (R1 + R2).",
    parts: [
      { name: "U", kind: "V", value: 9, ends: [1, 0], line: [[0, 4], [0, 0]], choices: [1.5, 3, 4.5, 6, 9, 12] },
      { name: "R1", kind: "R", value: 1000, ends: [1, 2], line: [[5, 4], [5, 2]], choices: ohms },
      { name: "R2", kind: "R", value: 2200, ends: [2, 0], line: [[5, 2], [5, 0]], choices: ohms },
    ],
    wires: [{ node: 1, line: [[0, 4], [5, 4]], flow: [1] }, { node: 0, line: [[5, 0], [0, 0]], flow: [2] }],
    marks: [{ node: 1, at: [2.5, 4] }, { node: 2, at: [5, 2], side: -1 }],
    window: 0.02, amperes: 0.003, volts: [0, 12],
  },
  rc: {
    name: "RC low-pass",
    text: "The capacitor fills through the resistor. After R · C seconds it has gone 63% of the way. With 1 kΩ and 1 µF, this is 1 ms. Fast changes do not get through.",
    parts: [
      { name: "U", kind: "_", value: 5, frequency: 100, ends: [1, 0], line: [[0, 4], [0, 0]], choices: [20, 50, 100, 200, 500, 1000], turns: "frequency" },
      { name: "R", kind: "R", value: 1000, ends: [1, 2], line: [[1.2, 4], [3.6, 4]], choices: ohms },
      { name: "C", kind: "C", value: 1e-6, ends: [2, 0], line: [[5, 4], [5, 0]], choices: farads },
    ],
    wires: [
      { node: 1, line: [[0, 4], [1.2, 4]], flow: [1] }, { node: 2, line: [[3.6, 4], [5, 4]], flow: [2] },
      { node: 0, line: [[5, 0], [0, 0]], flow: [2] },
    ],
    marks: [{ node: 1, at: [0, 4] }, { node: 2, at: [5, 4] }],
    window: 0.02, amperes: 0.003, volts: [-1, 6],
  },
  rlc: {
    name: "RLC ringing",
    text: "The coil keeps the current going, so the capacitor gets more than 5 V, and the charge swings back and forth. It rings at 1 / (2π √(L · C)) hertz. With R above 2 √(L / C), it stops ringing. For 10 mH and 1 µF, this is 200 Ω.",
    parts: [
      { name: "U", kind: "_", value: 5, frequency: 100, ends: [1, 0], line: [[0, 4], [0, 0]], choices: [50, 100, 200], turns: "frequency" },
      { name: "R", kind: "R", value: 22, ends: [1, 2], line: [[0.6, 4], [2.6, 4]], choices: [10, 22, 47, 100, 220, 470, 1000] },
      { name: "L", kind: "L", value: 0.01, ends: [2, 3], line: [[2.9, 4], [4.9, 4]], choices: [0.001, 0.0022, 0.0047, 0.01, 0.022] },
      { name: "C", kind: "C", value: 1e-6, ends: [3, 0], line: [[5.6, 4], [5.6, 0]], choices: farads },
    ],
    wires: [
      { node: 1, line: [[0, 4], [0.6, 4]], flow: [1] }, { node: 2, line: [[2.6, 4], [2.9, 4]], flow: [1] },
      { node: 3, line: [[4.9, 4], [5.6, 4]], flow: [3] }, { node: 0, line: [[5.6, 0], [0, 0]], flow: [3] },
    ],
    marks: [{ node: 1, at: [0, 4] }, { node: 3, at: [5.6, 4] }],
    others: [{ node: 2, at: [2.75, 4] }],
    window: 0.01, amperes: 0.03, volts: [-5, 10],
  },
  bridge: {
    name: "Wheatstone bridge",
    text: "The bridge in the middle has no current if R1 / R2 = R3 / R4. A small change of one resistor then shows clearly. Scales and thermometers use this.",
    parts: [
      { name: "U", kind: "V", value: 5, ends: [1, 0], line: [[0, 4], [0, 0]] },
      { name: "R1", kind: "R", value: 1000, ends: [1, 2], line: [[2.4, 4], [2.4, 2]] },
      { name: "R2", kind: "R", value: 2200, ends: [2, 0], line: [[2.4, 2], [2.4, 0]], choices: ohms },
      { name: "R3", kind: "R", value: 1000, ends: [1, 3], line: [[5.6, 4], [5.6, 2]] },
      { name: "R4", kind: "R", value: 1000, ends: [3, 0], line: [[5.6, 2], [5.6, 0]], choices: ohms },
      { name: "R5", kind: "R", value: 1000, ends: [2, 3], line: [[2.4, 2], [5.6, 2]] },
    ],
    wires: [
      { node: 1, line: [[0, 4], [2.4, 4]], flow: [1, 3] }, { node: 1, line: [[2.4, 4], [5.6, 4]], flow: [3] },
      { node: 0, line: [[5.6, 0], [2.4, 0]], flow: [4] }, { node: 0, line: [[2.4, 0], [0, 0]], flow: [2, 4] },
    ],
    marks: [{ node: 2, at: [2.4, 2], side: -1 }, { node: 3, at: [5.6, 2] }],
    others: [{ node: 1, at: [2.4, 4] }],
    window: 0.02, amperes: 0.003, volts: [0, 6],
  },
  rectifier: {
    name: "Rectifier",
    text: "The diode lets the current flow in one direction only. The capacitor stores charge at the top of each wave and feeds the resistor until the next one. A larger capacitor gives a smoother voltage.",
    parts: [
      { name: "U", kind: "~", value: 10, frequency: 50, ends: [1, 0], line: [[0, 4], [0, 0]] },
      { name: "D", kind: "D", value: 0, ends: [1, 2], line: [[0.9, 4], [2.9, 4]] },
      { name: "C", kind: "C", value: 2.2e-5, ends: [2, 0], line: [[3.7, 4], [3.7, 0]], choices: [1e-6, 4.7e-6, 1e-5, 2.2e-5, 4.7e-5, 1e-4] },
      { name: "R", kind: "R", value: 1000, ends: [2, 0], line: [[5.8, 4], [5.8, 0]], choices: [470, 1000, 2200, 4700] },
    ],
    wires: [
      { node: 1, line: [[0, 4], [0.9, 4]], flow: [1] }, { node: 2, line: [[2.9, 4], [3.7, 4]], flow: [2, 3] },
      { node: 2, line: [[3.7, 4], [5.8, 4]], flow: [3] }, { node: 0, line: [[5.8, 0], [3.7, 0]], flow: [3] },
      { node: 0, line: [[3.7, 0], [0, 0]], flow: [2, 3] },
    ],
    marks: [{ node: 1, at: [0, 4] }, { node: 2, at: [3.7, 4] }],
    window: 0.06, amperes: 0.03, volts: [-12, 12],
  },
};

/** The value of a part as text. */
export const valueOf = ({ kind, value }) => (kind === "D" ? "" : si(value, UNITS[kind]));

/** A new `CircuitLab` for these parts. */
export const build = (CircuitLab, parts) =>
  new CircuitLab(
    parts.map((p) => p.kind).join(""),
    Float64Array.from(parts.flatMap((p) => [p.value, p.frequency ?? 0])),
    Uint32Array.from(parts.flatMap((p) => p.ends)),
  );

const HALF = { V: 0.42, "~": 0.42, _: 0.42, R: 0.55, C: 0.09, L: 0.55, D: 0.2 };

/** The symbol of a part, around the origin and along x, for `s` pixels per unit. */
function symbol(c, kind, s, turn) {
  const half = HALF[kind] * s;
  c.beginPath();
  if (kind === "R") {
    c.moveTo(-half, 0);
    for (let i = 0; i < 6; i++) c.lineTo(-half + ((i + 0.5) * half) / 3, (i % 2 ? 1 : -1) * 0.2 * s);
    c.lineTo(half, 0);
  } else if (kind === "L") {
    c.moveTo(-half, 0);
    for (let i = 0; i < 4; i++) c.arc(-half + ((i + 0.5) * half) / 2, 0, half / 4, Math.PI, 0);
  } else if (kind === "C") {
    for (const x of [-half, half]) {
      c.moveTo(x, -0.42 * s);
      c.lineTo(x, 0.42 * s);
    }
  } else if (kind === "D") {
    c.moveTo(half, -0.27 * s);
    c.lineTo(half, 0.27 * s);
    c.moveTo(half, 0);
    c.lineTo(-half, -0.27 * s);
    c.lineTo(-half, 0.27 * s);
    c.closePath();
  } else {
    c.arc(0, 0, half, 0, 7);
    c.fillStyle = colors.stage;
    c.fill();
    c.stroke();
    c.beginPath();
    c.rotate(-turn);
    const wide = 0.24 * s;
    if (kind === "V") {
      // The first node is at the top, and there is the plus.
      c.moveTo(-0.11 * s, -0.17 * s);
      c.lineTo(0.11 * s, -0.17 * s);
      c.moveTo(0, -0.28 * s);
      c.lineTo(0, -0.06 * s);
      c.moveTo(-0.11 * s, 0.19 * s);
      c.lineTo(0.11 * s, 0.19 * s);
    } else if (kind === "~") {
      for (let i = 0; i <= 20; i++) c.lineTo(-wide + (wide * i) / 10, -0.16 * s * Math.sin((Math.PI * i) / 10));
    } else {
      for (const [x, y] of [[-1, 1], [-1, -1], [0, -1], [0, 1], [1, 1], [1, -1]]) c.lineTo(x * wide, 0.14 * y * s);
    }
  }
  c.stroke();
}

/** A view that shows all circuits. */
export const FRAME = { flat: true, target: [2.9, 2, 0], fit: [3.9, 2.75] };

/**
 * Draws a circuit.
 * @param state `voltages` of all nodes, and `moved`: how far the charges went in each part and each
 *   wire. `chosen` is the index of a part to point out.
 */
export function drawCircuit(view, circuit, parts, { voltages, moved, chosen = -1 }) {
  const c = view.context;
  const s = view.scale;
  const high = Math.max(...circuit.volts.map(Math.abs));
  const pixel = ([x, y]) => view.project([x, y, 0]);
  const tone = (node) => {
    if (!voltages) return colors.muted;
    const share = Math.min(1, Math.abs(voltages[node]) / high);
    return mix(colors.shape, voltages[node] < 0 ? colors.low : colors.high, Math.sqrt(share));
  };
  const stroke = (from, to, color, width = 4) => {
    const [[x0, y0], [x1, y1]] = [pixel(from), pixel(to)];
    c.beginPath();
    c.moveTo(x0, y0);
    c.lineTo(x1, y1);
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineCap = "round";
    c.stroke();
  };
  const between = ([p, q], t) => [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
  const size = ([p, q]) => Math.hypot(q[0] - p[0], q[1] - p[1]);
  /** Charges as dots with a fixed distance, except in the middle of a part. */
  const charges = (line, way, gap = 0) => {
    const length = size(line);
    c.fillStyle = colors.ink;
    for (let at = ((way % 0.5) + 0.5) % 0.5; at < length; at += 0.5) {
      if (Math.abs(at - length / 2) < gap) continue;
      const [x, y] = pixel(between(line, at / length));
      c.beginPath();
      c.arc(x, y, 3, 0, 7);
      c.fill();
    }
  };

  // The ground: this node has 0 volts.
  const [x, y] = pixel([0, 0]);
  c.strokeStyle = colors.muted;
  c.lineWidth = 2;
  c.beginPath();
  c.moveTo(x, y);
  c.lineTo(x, y + 12);
  for (let i = 0; i < 3; i++) {
    c.moveTo(x - 12 + 4 * i, y + 12 + 5 * i);
    c.lineTo(x + 12 - 4 * i, y + 12 + 5 * i);
  }
  c.stroke();

  circuit.wires.forEach(({ node, line }) => stroke(...line, tone(node)));
  parts.forEach(({ kind, ends, line }, i) => {
    const edge = HALF[kind] / size(line);
    stroke(line[0], between(line, 0.5 - edge), tone(ends[0]));
    stroke(between(line, 0.5 + edge), line[1], tone(ends[1]));
    const [px, py] = pixel(between(line, 0.5));
    const turn = Math.atan2(line[0][1] - line[1][1], line[1][0] - line[0][0]);
    if (i === chosen) {
      c.beginPath();
      c.arc(px, py, 0.72 * s, 0, 7);
      c.fillStyle = fade(colors.s2, 0.35);
      c.fill();
    }
    c.save();
    c.translate(px, py);
    c.rotate(turn);
    c.strokeStyle = colors.ink;
    c.lineWidth = 2.5;
    c.lineJoin = "round";
    symbol(c, kind, s, turn);
    c.restore();
  });
  if (moved) {
    circuit.wires.forEach(({ line }, i) => charges(line, moved.wires[i]));
    parts.forEach(({ kind, line }, i) => charges(line, moved.parts[i], HALF[kind] + 0.05));
  }
  parts.forEach(({ name, kind, value, line }) => {
    const [px, py] = pixel(between(line, 0.5));
    const text = [name, valueOf({ kind, value })];
    const upright = Math.abs(line[0][0] - line[1][0]) < 0.01;
    if (upright) text.filter(Boolean).forEach((t, k) => label(c, px + 0.36 * s + (HALF[kind] === 0.42 ? 0.16 * s : 0.1 * s), py - 2 + 16 * k, t, { light: k > 0 }));
    else label(c, px, py - 0.36 * s - 4, text.join("  ").trim(), { align: "center" });
  });
  // Without voltages, all nodes get their names.
  for (const { node, at, side = 1 } of voltages ? circuit.marks : [...circuit.marks, ...(circuit.others ?? [])]) {
    const [px, py] = pixel(at);
    c.beginPath();
    c.arc(px, py, 5, 0, 7);
    c.fillStyle = colors.ink;
    c.fill();
    const above = at[1] > 3.9;
    label(c, px + (above ? 0 : 10 * side), py + (above ? -12 : 18), voltages ? `${voltages[node].toFixed(2).replace("-", "−")} V` : `v${node}`, { align: above ? "center" : side < 0 ? "right" : "left" });
  }
}

/** Moves all charges with the present currents. */
export function moveCharges(circuit, moved, currents, dt) {
  const speed = (amperes) => Math.max(-4, Math.min(4, (1.1 * amperes) / circuit.amperes));
  currents.forEach((amperes, i) => (moved.parts[i] += speed(amperes) * dt));
  circuit.wires.forEach(({ flow }, i) => (moved.wires[i] += speed(flow.reduce((sum, p) => sum + currents[p], 0)) * dt));
}
