// Segments and answers between two computers over time, with the window of the sender.

import { View, colors, fade } from "../view.js";
import { caption, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { box, cross, groups, segment, write } from "../networks.js";
import { report } from "../uml.js";

const SEGMENTS = 40;
/** Seconds that the link needs for one segment. */
const SERVICE = 0.03;
/** With bad luck, the timeouts double again and again. This stops the simulation in any case. */
const LONGEST = 600;
/** One step of the player. The picture runs four times slower than the network. */
const TICK = 0.01;
const PHASES = ["slow", "avoid", "recover"];

export function mount(root, { TcpSimulation }) {
  const canvas = stage(root, "Two horizontal lines for the sender and the receiver. Segments go down and answers go up, while time runs to the right", "tall");
  legend(root, [["s1", "Segment"], ["s2", "Segment that is sent again"], ["s3", "Answer: the next number that is missing"], ["bad", "Lost"]]);
  const steps = player(root, { label: "Time", interval: 0.04, onChange: () => show() });
  const numbers = readouts(root, { arrived: "Arrived in order", again: "Sent again", window: "Window", speed: "Average speed", limit: "Receiver window / round trip" });
  const say = caption(root);
  const bar = controls(root);
  const loss = bar.slider("Lost on the way", { min: 0, max: 15, value: 6, format: (v) => `${v}%` }, () => run());
  const delay = bar.slider("Delay in one direction", { min: 20, max: 300, step: 10, value: 150, format: (v) => `${v} ms` }, () => run());
  const room = bar.slider("Window of the receiver", { min: 1, max: 16, value: 8 }, () => run());
  bar.button("Other losses", () => {
    seed += 1;
    steps.restart();
    run();
  });

  const view = new View(canvas, { flat: true });
  let seed = 5;
  let flights = [];
  let states = [];
  let end = 1;
  let dirty = true;

  function run() {
    const link = Float64Array.of(SERVICE, 1000, loss.value / 100, room.value);
    const simulation = new TcpSimulation(Float64Array.of(0, delay.value / 1000), SEGMENTS, link, seed);
    end = 0;
    while (!simulation.finished && end < LONGEST) simulation.runUntil((end += TICK));
    flights = groups(simulation.flights(), 7).map(([, answer, number, again, start, stop, fate]) => ({ answer, number, again, start, stop, fate }));
    states = groups(simulation.states(), 7).map(([time, , cause, oldest, next, window, phase]) => ({ time, cause, oldest, next, window, phase }));
    simulation.free();
    steps.setMax(Math.round(end / TICK), Math.min(steps.step, Math.round(end / TICK)));
    show();
  }

  const now = () => steps.step * TICK;
  const lastBefore = (list, time) => list.findLast((item) => item.time <= time);

  function show() {
    dirty = true;
    const time = now();
    const sent = flights.filter((f) => !f.answer && f.start <= time);
    const answers = flights.filter((f) => f.answer && f.start <= time);
    const arrived = answers.at(-1)?.number ?? 0;
    const state = lastBefore(states, time);
    numbers.set({
      arrived: `${arrived} of ${SEGMENTS}`,
      again: sent.filter((f) => f.again).length,
      window: Math.floor(Math.min(state?.window ?? 1, room.value)),
      speed: time > 0 ? `${digits(arrived / time, 2)} per second` : "–",
      limit: `${digits(room.value / (2 * delay.value / 1000 + SERVICE), 2)} per second`,
    });
    report("tcp", PHASES[state?.phase ?? 0]);
    say(explain(time, sent, state));
  }

  function explain(time, sent, state) {
    if (time === 0) return "The sender starts with a window of one segment. It has to find out how much the network can carry.";
    if (time >= end - TICK / 2) return `All ${SEGMENTS} segments arrived in order, after ${end.toFixed(2)} seconds. ${sent.filter((f) => f.again).length ? "The lost ones were sent again." : "Nothing had to be sent again."}`;
    const event = states.findLast((s) => s.time <= time && s.cause >= 2);
    if (event && time - event.time < 0.45) {
      if (event.cause === 2) return `The answer “${event.oldest} is missing” came three more times. So segment ${event.oldest} is lost: the sender repeats it at once, and makes the window half as large.`;
      return `No answer came in time. The sender repeats segment ${event.oldest} and starts again with a window of one.`;
    }
    const lost = flights.findLast((f) => f.fate && f.start <= time && time - f.start < 0.6);
    if (lost) return lost.answer ? `An answer got lost. That does no harm if a later one arrives, because each answer counts for all segments before it.` : `Segment ${lost.number} got lost. The sender does not know it yet.`;
    if (state && state.window >= room.value) return `The window is as large as the receiver allows. For each answer, the sender may send one more segment.`;
    return "Each new answer opens the window a bit more. The answer names the next segment that the receiver is waiting for.";
  }

  /** Places of the three parts of the picture. */
  function layout() {
    const { width, height } = view;
    const strip = { top: 26, height: 20 };
    const top = 78;
    const chart = { top: height - 0.24 * height, bottom: height - 22 };
    return { width, strip, top, bottom: chart.top - 42, chart, perSecond: Math.max(260, 0.45 * width), left: 12 };
  }

  function draw() {
    const c = view.context;
    const time = now();
    const { width, strip, top, bottom, chart, perSecond, left } = layout();
    view.clear();
    // The picture moves on when the present reaches three quarters of its width.
    const from = Math.max(0, time - (0.75 * width) / perSecond);
    const x = (t) => left + (t - from) * perSecond;

    // All segments in a row, with the window around the ones that may be on the way.
    const cell = (width - 2 * left) / SEGMENTS;
    const state = lastBefore(states, time) ?? { oldest: 0, window: 1 };
    const next = flights.reduce((most, f) => (!f.answer && f.start <= time ? Math.max(most, f.number + 1) : most), 0);
    const open = Math.max(1, Math.floor(Math.min(state.window, room.value)));
    for (let i = 0; i < SEGMENTS; i++) {
      const fill = i < state.oldest ? colors.s3 : i < next ? colors.s1 : fade(colors.shape, 0.35);
      box(c, left + i * cell + 0.5, strip.top, cell - 1, strip.height, { fill, radius: 2 });
      if (cell > 16) write(c, String(i), left + (i + 0.5) * cell, strip.top + strip.height / 2 + 0.5, { size: 11, color: i < next ? "#ffffff" : colors.muted });
    }
    const last = Math.min(SEGMENTS, state.oldest + open);
    if (state.oldest < SEGMENTS) box(c, left + state.oldest * cell - 1, strip.top - 4, (last - state.oldest) * cell + 2, strip.height + 8, { stroke: colors.ink, width: 2 });
    write(c, width < 520 ? "All segments, and the window as a frame" : "Answered in green, on the way in blue, and the window as a frame", left, 10, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });

    c.save();
    c.beginPath();
    c.rect(0, 50, width, view.height);
    c.clip();
    // Time grid for both lower parts.
    for (let t = Math.ceil(from * 4) / 4; x(t) < width; t += 0.25) {
      segment(c, x(t), top, x(t), chart.bottom, colors.line, 1);
      if (Math.round(t * 4) % 2 === 0) write(c, `${t.toFixed(1)} s`, x(t) + (t === 0 ? 8 : 0), view.height - 9, { size: 11, weight: 400, color: colors.muted });
    }
    segment(c, 0, top, width, top, colors.ink, 2);
    segment(c, 0, bottom, width, bottom, colors.ink, 2);
    write(c, "Sender", width - left, top - 13, { size: 13, align: "right", halo: true });
    write(c, "Receiver", width - left, bottom + 14, { size: 13, align: "right", halo: true });

    for (const f of flights) {
      if (f.start > time || x(f.stop) < -20) continue;
      const [y0, y1] = f.answer ? [bottom, top] : [top, bottom];
      const color = f.answer ? colors.s3 : f.again ? colors.s2 : colors.s1;
      const share = Math.min(1, (time - f.start) / (f.stop - f.start), f.fate ? 0.55 : 1);
      const [px, py] = [x(f.start + share * (f.stop - f.start)), y0 + share * (y1 - y0)];
      const moving = time < f.stop;
      segment(c, x(f.start), y0, px, py, fade(color, moving ? 0.9 : 0.4), f.answer ? 1.3 : 2);
      if (f.fate && share >= 0.55) cross(c, px, py, 5, colors.bad);
      else if (moving) {
        box(c, px - 11, py - 9, 22, 18, { fill: color, radius: 4 });
        write(c, String(f.number), px, py + 0.5, { size: 11, color: "#ffffff" });
      }
    }
    for (const s of states) {
      if (s.cause < 2 || s.time > time || x(s.time) < -80) continue;
      const color = s.cause === 3 ? colors.bad : colors.s2;
      segment(c, x(s.time), top - 7, x(s.time), chart.bottom, color, 1.5, [3, 4]);
      write(c, s.cause === 3 ? "timeout" : "3 equal answers", x(s.time) + 4, top - 13, { size: 12, align: "left", color, halo: true });
    }

    // The congestion window over the same time.
    const most = Math.max(room.value, 4);
    const y = (window) => chart.bottom - (chart.bottom - chart.top) * Math.min(1, window / (1.15 * most));
    segment(c, 0, chart.bottom, width, chart.bottom, colors.line, 1);
    segment(c, 0, y(room.value), width, y(room.value), colors.muted, 1, [6, 4]);
    write(c, `Window, at most ${room.value}`, width - left, y(room.value) - 9, { size: 12, align: "right", weight: 400, color: colors["ink-2"], halo: true });
    c.beginPath();
    c.moveTo(x(0), y(1));
    let before = 1;
    for (const s of states) {
      if (s.time > time) break;
      const window = Math.min(s.window, room.value);
      c.lineTo(x(s.time), y(before));
      c.lineTo(x(s.time), y(window));
      before = window;
    }
    c.lineTo(x(time), y(before));
    c.strokeStyle = colors.ink;
    c.lineWidth = 2;
    c.stroke();
    segment(c, x(time), top, x(time), chart.bottom, colors.muted, 1);
    c.restore();
  }

  run();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
