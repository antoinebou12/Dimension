// One step of a hanging net, move by move. Each move lowers the energy.

import { View, colors, draggable, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, legend, player, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, SPACING, ROUNDS] = [6, 5, 0.1, 4];
const FIELDS = 6;

export function mount(root, { VbdNet }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A net that hangs from two corners. Drag a point somewhere else.", "tall");
  const chart = lineChart(right, { title: "Energy after each move", x: "Move", y: "Joules", height: 220, log: true });
  const numbers = readouts(right, { round: "Round", energy: "Energy", saved: "Saved by this move" });
  const moves = player(root, { label: "Move", interval: 0.12, onChange: () => (dirty = true) });
  const say = caption(root);
  legend(root, [["s1", "First group"], ["s2", "Second group"], ["ink", "Held"]]);
  const bar = controls(root);
  bar.button("Pull somewhere else", () => {
    pulls += 1;
    pull();
  });
  const view = new View(canvas, { flat: true, target: [0, -0.24, 0], fit: [0.42, 0.42] });
  const net = new VbdNet(COLUMNS, ROWS, SPACING, 400);
  const rest = net.points();
  const springs = net.springs();
  const groups = net.colors();
  const held = net.held();
  let trace = [];
  let pulls = 0;
  let dirty = true;
  const free = held.reduce((n, h) => n + (h ? 0 : 1), 0);

  function pull() {
    for (let i = 0; i < rest.length / 2; i++) net.place(i, rest[2 * i], rest[2 * i + 1]);
    const [point, x, y] = [[27, 0.24, -0.6], [14, -0.3, 0.02], [29, 0.38, -0.12], [20, 0.1, 0.1]][pulls % 4];
    net.place(point, x, y);
    moves.restart();
    solve();
  }

  function solve() {
    trace = net.watch(ROUNDS);
    const count = (trace.length - 1) / FIELDS;
    const energies = Array.from({ length: count + 1 }, (_, i) => [i, i ? trace[FIELDS * i] : trace[0]]);
    // The energy can go below zero because of the weight, but a logarithm cannot.
    chart.update({ series: [{ name: "Energy", color: "s1", points: energies.map(([i, e]) => [i, Math.max(1e-6, e)]) }] });
    moves.setMax(count);
    dirty = true;
  }

  const point = (k) => Array.from(trace.subarray(1 + FIELDS * (k - 1), 1 + FIELDS * k));

  /** All places after `k` moves. */
  function places(k) {
    const flat = net.points();
    const all = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);
    for (let i = 1; i <= k; i++) {
      const [who, , , x, y] = point(i);
      all[who] = [x, y, 0];
    }
    return all;
  }

  draggable(view, () => places(moves.step).map((at, i) => ({ at, i })).filter(({ i }) => !held[i]).map(({ at, i }) => ({
    at,
    reach: 24,
    move: ([x, y]) => {
      net.place(i, Math.max(-0.42, Math.min(0.42, x)), Math.max(-0.64, Math.min(0.16, y)));
      solve();
      moves.go(0);
    },
  })));

  function draw() {
    const k = moves.step;
    const all = places(k);
    view.clear();
    for (let i = 0; i < springs.length; i += 2) {
      const [a, b] = [all[springs[i]], all[springs[i + 1]]];
      const stretch = Math.hypot(a[0] - b[0], a[1] - b[1]) / SPACING - 1;
      view.line(a, b, stretch > 0.02 ? fade(colors.bad, Math.min(1, 0.35 + stretch)) : colors.shape, 2);
    }
    all.forEach((at, i) => view.dot(at, 6, held[i] ? colors.ink : groups[i] ? colors.s2 : colors.s1, { lift: 1 }));
    let energy = trace[0];
    if (k) {
      const [who, x, y, toX, toY, after] = point(k);
      energy = after;
      const before = k > 1 ? point(k - 1)[5] : trace[0];
      view.arrow([x, y, 0], [toX - x, toY - y, 0], colors.ink, 2.5, 5);
      view.dot([toX, toY, 0], 9, groups[who] ? colors.s2 : colors.s1, { lift: 4 });
      numbers.set({ saved: `${digits(Math.max(0, before - after), 2)} J` });
      say(`Only the large point moves, to the lowest place it can find. All others hold still. ${groups[who] ? "Its group" : "The first group"} could move all at once, because no spring connects two points of the same color.`);
    } else {
      numbers.set({ saved: "–" });
      say("The start of the step. Red springs are too long. Drag a point, or press Play.");
    }
    numbers.set({ round: k ? `${Math.ceil(k / free)} of ${ROUNDS}` : "–", energy: `${digits(energy, 3)} J` });
    view.flush();
    chart.update({ marker: k });
  }

  pull();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      moves.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
