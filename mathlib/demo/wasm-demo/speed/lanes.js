// The same loop twice on one clock: one number for each instruction, and four numbers in lanes.

import { View, colors, mix } from "../../demos/js/view.js";
import { label } from "../../demos/js/plot.js";
import { caption, choice, controls, h, player, readouts, stage } from "../../demos/js/ui.js";

const WORK = {
  add: { name: "Add", sign: "+", out: "a+b", verb: "adds" },
  scale: { name: "Scale", sign: "×", out: "s×a", verb: "multiplies" },
  dot: { name: "Dot product", sign: "×", out: "sum", verb: "multiplies" },
};
const FACTOR = 2;
const FIRST = { a: [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9], b: [2, 7, 1, 8, 2, 8, 1, 8, 2, 8, 4, 5, 9, 4, 5] };
/** Instructions in one second. */
const PACE = 1.1;

const ease = (t) => t * t * (3 - 2 * t);
const part = (t, from, to) => ease(Math.max(0, Math.min(1, (t - from) / (to - from))));

/** A box with a number in it. */
function cell(c, [x, y, w, height], text, { fill = null, edge = colors.line, ink = colors.ink, size = 13, alpha = 1 } = {}) {
  c.globalAlpha = alpha;
  c.beginPath();
  c.roundRect(x + 1, y + 1, w - 2, height - 2, 4);
  if (fill) {
    c.fillStyle = fill;
    c.fill();
  }
  if (edge) {
    c.strokeStyle = edge;
    c.lineWidth = 1;
    c.stroke();
  }
  if (text !== "") {
    c.font = `600 ${size}px system-ui, sans-serif`;
    c.textAlign = "center";
    c.fillStyle = ink;
    c.fillText(text, x + w / 2, y + height / 2 + 0.36 * size);
  }
  c.globalAlpha = 1;
}

/** One of the two loops: its rounds from the library, and the picture of the round at a moment. */
class Loop {
  constructor(root, title, lanes) {
    this.lanes = lanes;
    const box = h("div");
    root.append(box);
    box.append(h("h3", {}, title));
    this.canvas = stage(box, `${title}: numbers go from memory into a register, and the result goes back.`, "loop");
    this.view = new View(this.canvas, { flat: true, orbit: false });
    this.numbers = readouts(box, { done: "Instructions" });
  }

  load(lib, state) {
    const { work, double, n } = state;
    const lists = [state.a, state.b].map((list) => Float64Array.from(list.slice(0, n)));
    const flat = lib.laneRounds(work, FACTOR, ...lists, double, this.lanes);
    this.state = state;
    this.rounds = [];
    let start = 0;
    for (let i = 0; i < flat.length; i += 8) {
      const [at, lanes, , , , , total, instructions] = flat.slice(i, i + 8);
      this.rounds.push({ at, lanes, results: [...flat.slice(i + 2, i + 2 + lanes)], total, instructions, start });
      start += instructions;
    }
    this.count = start;
  }

  /** The round at a time, counted in instructions, and how far it is. A step shows its end. */
  at(time) {
    if (time <= 0) return null;
    const round = this.rounds.find((one) => time <= one.start + one.instructions) ?? this.rounds.at(-1);
    return { ...round, local: Math.min(time, this.count) - round.start };
  }

  /** Boxes of all numbers in memory, and of the lanes. */
  layout() {
    const { width, height } = this.view;
    const { double, n } = this.state;
    const wide = Math.min(30, (width - 50) / 15);
    const left = Math.max(38, (width - n * wide) / 2 + 8);
    const tall = Math.min(28, height * 0.08);
    const row = (y) => Array.from({ length: n }, (_, i) => [left + i * wide, y, wide, tall]);
    // A register is 16 bytes wide in both pictures and for both kinds of numbers.
    const register = Math.min(184, (width - 66) / 2);
    const each = double ? register / 2 : register / 4;
    const registers = double && this.lanes ? 2 : 1;
    const gap = 10;
    const from = Math.max(30, (width - registers * register - (registers - 1) * gap) / 2);
    const lane = (y) => (i) => {
      const at = double ? Math.floor(i / 2) : 0;
      const inside = double ? i % 2 : i;
      return [from + at * (register + gap) + inside * each, y, each, tall + 2];
    };
    const y = (part) => part * height;
    return {
      tall, registers, register, each, left, wide,
      frame: (i, top) => [from + i * (register + gap), top, register, tall + 2],
      a: row(y(0.06)), b: row(y(0.16)), out: row(y(0.86)),
      factor: [left, y(0.16), wide, tall],
      ra: lane(y(0.34)), rb: lane(y(0.44)), rr: lane(y(0.57)),
      sum: [width / 2 - 34, y(0.85), 68, tall + 4],
      across: y(0.7),
    };
  }

  draw(time) {
    const { view, state } = this;
    const c = view.context;
    view.clear();
    const { work, a, b, n, double } = state;
    const place = this.layout();
    const now = this.at(time);
    const tints = { a: mix(colors.s1, colors.stage, 0.72), b: mix(colors.s2, colors.stage, 0.72), r: mix(colors.s3, colors.stage, 0.7) };
    const small = Math.min(13, place.wide * 0.62);
    const inRound = (i) => now && i >= now.at && i < now.at + now.lanes;
    const stored = (i) => now && (i < now.at || (inRound(i) && this.phase(now, i - now.at).stored >= 1));

    const name = (text, [, y, , tall], color) => label(c, place.left - 9, y + tall / 2 + 5, text, { align: "right", color });
    name("a", place.a[0], colors.s1);
    for (let i = 0; i < n; i++) cell(c, place.a[i], a[i], { fill: inRound(i) ? tints.a : null, size: small });
    if (work === "scale") {
      name("s", place.factor, colors.s2);
      cell(c, place.factor, FACTOR, { fill: now?.at === 0 ? tints.b : null, size: small });
      label(c, place.factor[0] + place.wide + 8, place.factor[1] + 18, this.lanes ? "a copy for each lane" : "one factor for all", { light: true, color: colors.muted });
    } else {
      name("b", place.b[0], colors.s2);
      for (let i = 0; i < n; i++) cell(c, place.b[i], b[i], { fill: inRound(i) ? tints.b : null, size: small });
    }

    this.registers(place, double);
    const lanes = now?.lanes ?? 0;
    const factorStays = work === "scale" && now && now.at > 0;
    for (let i = 0; i < lanes; i++) {
      const { loaded, done } = this.phase(now, i);
      this.fly(place.a[now.at + i], place.ra(i), loaded, a[now.at + i], tints.a);
      if (work !== "scale") this.fly(place.b[now.at + i], place.rb(i), loaded, b[now.at + i], tints.b);
      else this.fly(place.factor, place.rb(i), factorStays ? 1 : loaded, FACTOR, tints.b);
      if (done > 0) cell(c, place.rr(i), now.results[i], { fill: tints.r, edge: null, alpha: done });
    }
    const [x, y] = place.ra(0);
    label(c, x - 10, (y + place.rb(0)[1] + place.tall) / 2 + 6, WORK[work].sign, { align: "right", size: 17 });
    label(c, x - 10, place.rr(0)[1] + place.tall / 2 + 6, "=", { align: "right", size: 17 });

    if (work === "dot") this.across(place, now, tints.r);
    else {
      name(WORK[work].out, place.out[0], colors.s3);
      for (let i = 0; i < n; i++) {
        const done = stored(i);
        cell(c, place.out[i], done ? this.result(i) : "", { fill: done ? tints.r : null, size: small });
      }
      for (let i = 0; i < lanes; i++) {
        const { stored: way } = this.phase(now, i);
        if (way > 0 && way < 1) this.fly(place.rr(i), place.out[now.at + i], way, now.results[i], tints.r);
      }
    }
  }

  /** How far a lane is with loading, computing and storing, each from 0 to 1. */
  phase({ local, lanes }, lane) {
    // Two registers of f64 need one instruction each.
    const late = this.state.double && lanes === 4 && lane > 1 ? 1 : 0;
    const t = local - late;
    return { loaded: part(t, 0, 0.4), done: part(t, 0.45, 0.6), stored: part(t, 0.68, 1) };
  }

  result(i) {
    const round = this.rounds.find((one) => i < one.at + one.lanes);
    return round.results[i - round.at];
  }

  registers(place, double) {
    const c = this.view.context;
    for (const lane of [place.ra, place.rb, place.rr]) {
      const top = lane(0)[1];
      for (let i = 0; i < place.registers; i++) {
        const [x, y, w, tall] = place.frame(i, top);
        cell(c, [x, y, w, tall], "", { fill: mix(colors.stage, colors.line, 0.35), edge: colors.muted });
        for (let k = 1; k < (double ? 2 : 4); k++) {
          c.beginPath();
          c.moveTo(x + k * place.each, y + 2);
          c.lineTo(x + k * place.each, y + tall - 2);
          c.strokeStyle = colors.line;
          c.stroke();
        }
      }
    }
    const [x, y, w] = place.frame(0, place.ra(0)[1]);
    label(c, x + w / 2, y - 7, place.registers > 1 ? "register, 16 bytes" : `register, 16 bytes, room for ${double ? 2 : 4} numbers`,
      { light: true, align: "center", color: colors.muted });
    if (place.registers > 1) {
      const [right, , wide] = place.frame(1, 0);
      label(c, right + wide / 2, y - 7, "register, 16 bytes", { light: true, align: "center", color: colors.muted });
    }
  }

  /** The sum of the lanes, one after the other, and then the sum so far. */
  across(place, now, tint) {
    const c = this.view.context;
    const { rounds } = this;
    const [x, y, w, tall] = place.sum;
    label(c, x - 10, y + tall / 2 + 5, "sum", { align: "right", color: colors.s3 });
    const before = now ? (rounds[rounds.findIndex((one) => one.at === now.at) - 1]?.total ?? 0) : 0;
    const adds = now ? now.instructions - (now.lanes === 1 ? 1 : this.state.double ? 2 : 1) : 0;
    const spent = now ? now.local - (now.instructions - adds) : 0;
    const stored = now && spent >= adds;
    cell(c, place.sum, stored ? now.total : before, { fill: stored ? tint : null, size: 15 });
    if (!now || spent <= 0 || stored) return;
    // A number walks along the lanes and collects them.
    const lane = Math.min(now.lanes - 1, Math.floor(spent + 1e-9));
    const way = part(spent - Math.floor(spent + 1e-9), 0.1, 0.9);
    const under = (i) => [place.rr(i)[0], place.across, place.each, tall];
    const upTo = now.results.slice(0, lane + 1).reduce((total, v) => total + v, 0);
    const last = lane === now.lanes - 1;
    const goal = last ? place.sum : under(lane + 1);
    label(c, under(0)[0] - 10, place.across + tall / 2 + 6, "+", { align: "right", size: 17 });
    this.fly(lane === 0 && way < 0.05 ? place.rr(0) : under(lane), goal, way, upTo, tint);
  }

  fly([x0, y0, w0, h0], [x1, y1, w1, h1], t, text, fill) {
    if (t <= 0) return;
    const at = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, w0 + (w1 - w0) * t, h0 + (h1 - h0) * t];
    cell(this.view.context, at, text, { fill, edge: null });
  }
}

export function mount(root, lib) {
  const state = { work: "add", double: false, n: 10, a: [...FIRST.a], b: [...FIRST.b] };
  const top = h("div", { class: "choices" });
  const pair = h("div", { class: "pair" });
  root.append(top, pair);
  choice(top, "Work", Object.entries(WORK).map(([id, { name }]) => [id, name]), "add", (id) => change({ work: id }));
  choice(top, "Kind of numbers", [["f32", "f32"], ["f64", "f64"]], "f32", (id) => change({ double: id === "f64" }));
  const [one, four] = [new Loop(pair, "One at a time", false), new Loop(pair, "Four at a time", true)];
  const steps = player(root, { label: "Instruction", interval: 1 / PACE, onChange: () => explain() });
  const say = caption(root);
  controls(root).slider("Numbers in each list", { min: 1, max: 15, value: state.n }, (n) => change({ n }));

  let time = 0;
  let drawn = "";

  function change(next = {}) {
    Object.assign(state, next);
    for (const loop of [one, four]) loop.load(lib, state);
    time = 0;
    drawn = "";
    steps.restart();
    steps.setMax(one.count, one.count);
  }

  /** What the lanes do in this instruction. */
  function explain() {
    const { step } = steps;
    const { verb } = WORK[state.work];
    for (const loop of [one, four]) loop.numbers.set({ done: `${Math.min(step, loop.count)} of ${loop.count}` });
    if (step === 0) return say("Both start at the same time with the same numbers. Tap a number to change it.");
    if (step > four.count && step < one.count) {
      return say(`Four at a time is done after ${four.count} instructions. One at a time still has ${one.count - step} to go.`);
    }
    if (step === one.count) {
      const times = Number((one.count / four.count).toFixed(1));
      if (four.count === one.count) return say(`${one.count} instructions on both sides. These few numbers do not fill the lanes.`);
      return say(`${one.count} instructions against ${four.count}. The lanes need ${times} times fewer${state.work === "dot" ? ", and not 4 times, because of the sum across them" : ""}.`);
    }
    const { at, lanes, local, instructions } = four.at(step);
    if (lanes === 1) {
      const rest = state.n % 4;
      return say(`${rest === 1 ? "The last number does" : `The last ${rest} numbers do`} not fill the lanes. ${rest === 1 ? "It goes" : "They go"} one by one, as on the other side.`);
    }
    const adds = state.work === "dot" ? local - (instructions - 4) : 0;
    if (adds > 0) {
      return say(adds < 4 ? "A sum across the lanes. The lanes cannot help here: these are single additions, one after the other."
        : "The sum of the lanes goes to the sum so far.");
    }
    const [from, to] = state.double ? [at + 2 * local - 1, at + 2 * local] : [at + 1, at + 4];
    return say(`One instruction ${verb} the numbers ${from} ${state.double ? "and" : "to"} ${to}${state.double ? ". An f64 needs 8 bytes, so only two fit into a register" : ", all at the same time"}.`);
  }

  /** The number under a pointer, as `[list, index]`. */
  function hit(loop, event) {
    const box = loop.canvas.getBoundingClientRect();
    const [px, py] = [event.clientX - box.left, event.clientY - box.top];
    const place = loop.layout();
    for (const list of state.work === "scale" ? ["a"] : ["a", "b"]) {
      const i = place[list].findIndex(([x, y, w, tall]) => px >= x && px < x + w && Math.abs(py - y - tall / 2) < tall / 2 + 4);
      if (i >= 0) return [list, i];
    }
    return null;
  }
  for (const loop of [one, four]) {
    loop.canvas.addEventListener("click", (event) => {
      const found = hit(loop, event);
      if (!found) return;
      const [list, i] = found;
      state[list][i] = (state[list][i] % 9) + 1;
      const { step } = steps;
      for (const each of [one, four]) each.load(lib, state);
      steps.go(step);
      drawn = "";
    });
    loop.canvas.addEventListener("pointermove", (event) => (loop.canvas.style.cursor = hit(loop, event) ? "pointer" : ""));
  }

  change();
  return {
    frame(dt) {
      steps.tick(dt);
      const goal = steps.step;
      // Going on is a movement, and going back is a jump.
      if (goal < time || goal > time + 1.01) time = Math.max(0, goal - 1);
      time = Math.min(goal, time + dt * PACE * 1.25);
      const key = [time, one.view.width, one.view.height].join();
      if (key === drawn && !one.view.dirty && !four.view.dirty) return;
      drawn = key;
      for (const loop of [one, four]) {
        loop.view.dirty = false;
        loop.draw(time);
      }
    },
    redraw: () => (drawn = ""),
  };
}
