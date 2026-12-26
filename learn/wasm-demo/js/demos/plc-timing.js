// One button, an edge, a delay and a counter, as signals over time.

import { View, colors, fade } from "../view.js";
import { label } from "../plot.js";
import { drawLadder, holdable, ladderHeight, readProgram } from "../ladder.js";
import { controls, h, readouts, stage } from "../ui.js";

const SCAN = 10; // milliseconds
const SHOWN = 800; // scans in the picture, for 8 seconds
const PATTERN = [[600, 300], [500, 1400], [600, 250], [900, 1200], [1200, 0]]; // pause and press
const LANES = [
  { name: "Button", bit: 0, color: "s1" },
  { name: "Edge", bit: 2, color: "s2" },
  { name: "Timer", value: 1, most: 800, color: "s3" },
  { name: "Late", bit: 3, color: "s3" },
  { name: "Count", value: 2, most: 3, color: "ink" },
  { name: "Third", bit: 4, color: "ink" },
];

export function mount(root, { PlcMachine }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "The signals of the last eight seconds, one lane for each"), { flat: true });
  const ladder = new View(stage(right, "The ladder diagram, with the power in green"), { flat: true });
  const bar = controls(root);
  const press = bar.button("Hold me", () => {});
  const clear = bar.button("Clear the count", () => {});
  const numbers = readouts(root, { edges: "Edges", late: "Timer", count: "Count" });

  const machine = new PlcMachine("bench");
  const program = readProgram(machine.program());
  const names = machine.names();
  ladder.canvas.style.height = `${ladderHeight(program)}px`;
  let own = true; // the pattern presses the button until you do
  let since = 0;
  let edges = 0;
  let wait = 0;
  let history = [];
  let dirty = true;
  // The first press of the reader ends the pattern and lets go of both wires.
  const take = () => {
    if (!own) return;
    own = false;
    machine.wire(0, false);
    machine.wire(1, false);
  };
  for (const button of [press, clear]) {
    button.addEventListener("pointerdown", take);
    button.addEventListener("keydown", (e) => (e.key === " " || e.key === "Enter") && take());
  }
  const buttons = [press, clear].map((button, input) => holdable(button, { wire: (on) => machine.wire(input, on), waits: () => false }));

  function scan() {
    if (own) {
      // Goes through the pattern again and again.
      const whole = since % PATTERN.flat().reduce((a, b) => a + b, 0);
      let rest = whole;
      let down = false;
      for (const [off, on] of PATTERN) {
        if (rest < off + on) {
          down = rest >= off;
          break;
        }
        rest -= off + on;
      }
      machine.wire(0, down);
      machine.wire(1, whole < SCAN); // clears the count at the start
      since += SCAN;
    }
    machine.scan(SCAN);
    buttons.forEach((b) => b.scanned());
    const [bits, values] = [machine.bits(), machine.values()];
    edges += bits[2];
    history.push(LANES.map((lane) => (lane.most ? Math.min(1, values[lane.value] / lane.most) : bits[lane.bit])));
    if (history.length > SHOWN) history.shift();
    dirty = true;
  }

  function draw() {
    const [bits, values] = [machine.bits(), machine.values()];
    drawLadder(ladder, program, { on: (name) => bits[names.indexOf(name)] === 1, powers: machine.powers(), values });
    view.clear();
    const c = view.context;
    const [x0, x1] = [64, view.width - 12];
    const lane = (view.height - 34) / LANES.length;
    const x = (i) => x0 + ((i + SHOWN - history.length) * (x1 - x0)) / SHOWN;
    LANES.forEach(({ name, color }, k) => {
      const base = 10 + (k + 1) * lane - 6;
      const tall = lane - 16;
      label(c, 8, base - tall / 2 + 5, name, { size: 12, color: colors["ink-2"] });
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.beginPath();
      c.moveTo(x0, base);
      c.lineTo(x1, base);
      c.stroke();
      if (!history.length) return;
      c.beginPath();
      c.moveTo(x(0), base);
      history.forEach((row, i) => {
        // Straight steps: the value stays until the next scan.
        c.lineTo(x(i), base - tall * row[k]);
        c.lineTo(x(i + 1), base - tall * row[k]);
      });
      c.strokeStyle = colors[color];
      c.lineWidth = 2;
      c.lineJoin = "miter";
      c.stroke();
      c.lineTo(x(history.length), base);
      c.closePath();
      c.fillStyle = fade(colors[color], 0.18);
      c.fill();
    });
    for (let s = 0; s <= 8; s += 2) label(c, x1 - ((x1 - x0) * s) / 8, view.height - 8, s ? `−${s} s` : "now", { align: s ? "center" : "right", light: true, color: colors.muted });
    numbers.set({ edges, late: `${values[1]} ms`, count: values[2] });
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait = Math.min(100, wait + 1000 * dt);
      for (; wait >= SCAN; wait -= SCAN) scan();
      if (dirty || view.dirty || ladder.dirty) draw();
      dirty = view.dirty = ladder.dirty = false;
    },
  };
}
