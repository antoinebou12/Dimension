// A stack of boxes: each sweep brings the forces between them closer to the weight above.

import { View, colors, fade } from "../view.js";
import { label } from "../plot.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, player, readouts, stage } from "../ui.js";

const SWEEPS = 60;
const MOST = 20000;
/** Below this error, a line of the chart ends. */
const DONE = 1e-7;
const ORDERS = [["up", "From the ground up"], ["down", "From the top down"], ["together", "All at the same time"]];
/** The same in the chart, where space is short. */
const SHORT = { up: "Ground up", down: "Top down", together: "At once" };

export function mount(root, { BoundedLab }) {
  const view = new View(stage(root, "A stack of boxes, and next to each contact a bar for its force, with a line for the exact one", "tall"), { flat: true });
  const say = caption(root);
  const steps = player(root, { label: "Sweep", interval: 0.35, onChange: () => show() });
  const row = controls(root);
  const count = row.slider("Boxes", { min: 2, max: 14, value: 8 }, () => change());
  const heavy = row.slider("Weight of the top box", { min: 1, max: 20, step: 0.1, value: 1 }, () => change());
  const pull = row.slider("Pull on the top box", { min: 0, max: 30, value: 0 }, () => change());
  const order = row.select("Order", ORDERS, "up", () => change(true));
  const beyond = row.slider("Overshoot", { min: 1, max: 1.95, step: 0.05, value: 1 }, () => change(true));
  const warm = row.toggle("Start from the last answer", false, () => change(true));
  const out = readouts(root, { sweeps: "Sweeps until each force is 1% right", worst: "Largest error now" });
  const chart = lineChart(root, { title: "Largest error of a force", x: "Sweeps", y: "Error", log: true, height: 230 });

  let masses = [];
  let states = [];
  let exact = [];
  /** The forces that the search ended with, 1% right, for these boxes and for the ones before. */
  let [answer, last] = [[], []];

  const wrong = (forces) => Math.max(...forces.map((f, i) => Math.abs(f - exact[i])));

  function run(lab, start, way, overshoot, most) {
    lab.setPlace(Float64Array.from(start));
    const all = [Array.from(lab.place())];
    for (let i = 0; i < most; i++) {
      if (way === "together") lab.moveAll();
      else lab.sweep(way === "down", overshoot);
      all.push(Array.from(lab.place()));
    }
    return all;
  }

  function change(sameBoxes = false) {
    if (!sameBoxes) last = answer;
    const n = count.value;
    masses = Array.from({ length: n }, (_, i) => (i === n - 1 ? heavy.value : 1));
    const lifts = masses.map((_, i) => (i === n - 1 ? pull.value : 0));
    const lab = BoundedLab.stack(Float64Array.from(masses), Float64Array.from(lifts));
    exact = Array.from(lab.solution());
    const zero = new Array(n).fill(0);
    const start = warm.checked && last.length === n ? last : zero;
    states = run(lab, start, order.value, beyond.value, SWEEPS);

    const near = 0.01 * Math.max(...exact, 1e-9);
    lab.setPlace(Float64Array.from(start));
    let sweeps = 0;
    while (sweeps < MOST && wrong(Array.from(lab.place())) > near) {
      order.value === "together" ? lab.moveAll() : lab.sweep(order.value === "down", beyond.value);
      sweeps++;
    }
    answer = Array.from(lab.place());
    const size = Math.max(...exact, 1e-9);
    // Next to the search with these settings, the chart has the plain one, and the one of Jacobi.
    const plain = order.value === "together" || (beyond.value === 1 && start === zero);
    const lines = [["together", "s3"], ["up", "s2"]].filter(([id]) => id !== order.value || !plain).map(([id, color]) => [SHORT[id], color, run(lab, zero, id, 1, SWEEPS)]);
    lines.push([plain ? SHORT[order.value] : "Yours", "s1", states]);
    chart.update({ series: lines.map(([name, color, all]) => ({ name, color, points: all.map((f, i) => [i, Math.max(wrong(f) / size, DONE)]).filter(([i]) => i === 0 || wrong(all[i - 1]) / size > DONE) })) });
    lab.free();
    beyond.input.disabled = order.value === "together";
    out.set({ sweeps: sweeps < MOST ? sweeps : `more than ${MOST}` });
    steps.setMax(SWEEPS, warm.checked ? 0 : Math.min(steps.step, SWEEPS));
    show();
  }

  function show() {
    view.dirty = true;
    if (!states.length) return;
    const forces = states[steps.step];
    const size = Math.max(...exact, 1e-9);
    const worst = (100 * wrong(forces)) / size;
    out.set({ worst: worst < 0.01 ? "less than 0.01%" : `${digits(worst, 2)}%` });
    chart.update({ marker: steps.step });
    const loose = exact.at(-1) === 0;
    if (steps.step === 0 && !warm.checked) say("No contact pushes yet. Without forces, the whole stack would fall into the ground.");
    else if (steps.step <= 2 && order.value === "down" && !warm.checked) say("Only the ground notices the fall at first. From the top down, the news travels up by one box per sweep.");
    else if (loose) say(`The pull is at least the weight of the top box, so it comes off. Its contact would have to pull, and the wall at 0 forbids that.`);
    else if (wrong(forces) / size < 0.01) say("Each contact now carries the weight of all boxes above it.");
    else if (heavy.value > 4) say("A heavy box on top of light ones is the hard case. Each light box passes on only a little of the push in each sweep.");
    else say("Each contact pushes as much as the boxes next to it need at this moment. The exact forces come out only after many sweeps.");
  }

  function draw() {
    view.clear();
    const { context: c, width, height } = view;
    const n = masses.length;
    const ground = height - 42;
    const tall = Math.min(46, (ground - 30) / n);
    const wide = Math.min(110, 0.24 * width);
    const middle = 0.24 * width;
    const [from, to] = [0.46 * width, width - 58];
    const forces = states[steps.step];
    const most = 1.1 * Math.max(...exact, ...forces, 1);
    const at = (force) => from + (force / most) * (to - from);

    c.fillStyle = fade(colors.muted, 0.35);
    c.fillRect(middle - 0.9 * wide, ground, 1.8 * wide, 8);
    masses.forEach((mass, i) => {
      const y = ground - (i + 1) * tall;
      const special = i === n - 1 && mass > 1;
      c.fillStyle = special ? fade(colors.s2, 0.75) : colors.shape;
      c.strokeStyle = colors.stage;
      c.lineWidth = 2;
      c.fillRect(middle - wide / 2, y, wide, tall);
      c.strokeRect(middle - wide / 2, y, wide, tall);
      label(c, middle, y + tall / 2 + 5, String(mass), { align: "center" });
    });
    if (pull.value > 0) {
      const top = ground - n * tall;
      c.strokeStyle = c.fillStyle = colors.s2;
      c.lineWidth = 3;
      c.beginPath();
      c.moveTo(middle, top);
      c.lineTo(middle, 14);
      c.stroke();
      c.beginPath();
      c.moveTo(middle, 6);
      c.lineTo(middle - 7, 18);
      c.lineTo(middle + 7, 18);
      c.fill();
    }

    const thick = Math.min(18, 0.55 * tall);
    label(c, from, height - 10, width > 560 ? "Force of each contact so far, and the exact one as a line" : "Force, and the exact one", { color: colors.muted, light: true });
    forces.forEach((force, i) => {
      const y = ground - i * tall;
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.beginPath();
      c.moveTo(middle + wide / 2, y);
      c.lineTo(from, y);
      c.stroke();
      c.fillStyle = colors.s1;
      c.fillRect(from, y - thick / 2, Math.max(1, at(force) - from), thick);
      c.strokeStyle = colors.ink;
      c.lineWidth = 2;
      c.beginPath();
      c.moveTo(at(exact[i]), y - thick / 2 - 3);
      c.lineTo(at(exact[i]), y + thick / 2 + 3);
      c.stroke();
      label(c, Math.max(at(force), at(exact[i])) + 7, y + 5, exact[i].toFixed(0), { light: true });
    });
    view.flush();
  }

  change();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
