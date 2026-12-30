// Several senders on one link: their windows as saw teeth, the queue, and the parts they get.

import { View, colors, fade } from "../view.js";
import { barChart } from "../chart.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { groups, segment, write } from "../networks.js";

const END = 60;
const TICK = 0.2;
/** Seconds for one segment, so the link carries 100 per second. */
const SERVICE = 0.01;
const DELAY = 0.05;
/** Seconds between the starts of two senders. */
const LATER = 8;
const COLORS = ["s1", "s2", "s3", "high"];
/** Seconds over which the parts are measured. */
const SPAN = 10;

export function mount(root, { TcpSimulation, tcpFairness }) {
  const canvas = stage(root, "The windows of all senders over one minute, and below it the queue in front of the link");
  legend(root, [["s1", "First sender"], ["s2", "Second sender"], ["s3", "Third sender"], ["muted", "Queue in front of the link"], ["bad", "Dropped, because the queue was full"]]);
  const steps = player(root, { label: "Time", interval: 0.03, onChange: () => show() });
  const parts = barChart(root, { title: `Segments per second in the last ${SPAN} seconds`, format: (v) => v.toFixed(0) });
  const numbers = readouts(root, { fairness: "Fairness (1 is equal)", used: "Link in use", queue: "Queue", wait: "Wait in the queue" });
  const say = caption(root);
  const bar = controls(root);
  const count = bar.slider("Senders", { min: 1, max: 3, value: 2 }, () => run());
  const room = bar.slider("Longest queue", { min: 2, max: 60, value: 20 }, () => run());
  const far = bar.toggle("The first sender is three times as far away", false, () => run());

  const view = new View(canvas, { flat: true });
  let samples = [];
  let windows = [];
  let drops = [];
  let dirty = true;

  function run() {
    const flows = Array.from({ length: count.value }, (_, i) => [i * LATER, i === 0 && far.checked ? 3 * DELAY : DELAY]);
    const simulation = new TcpSimulation(Float64Array.from(flows.flat()), 0, Float64Array.of(SERVICE, room.value, 0, 1000), 1);
    samples = [];
    for (let i = 0; i <= END / TICK; i++) {
      simulation.runUntil(i * TICK);
      samples.push({ delivered: Array.from(simulation.delivered()), queue: simulation.queueLength() });
    }
    windows = Array.from({ length: count.value }, () => []);
    // Equal answers blow the window up for a moment. This is only a trick to keep sending.
    for (const [time, flow, cause, , , window] of groups(simulation.states(), 7)) if (cause !== 1) windows[flow].push([time, cause === 2 ? window - 3 : window]);
    drops = groups(simulation.flights(), 7).filter((f) => f[6] === 2).map((f) => ({ flow: f[0], time: f[4] }));
    simulation.free();
    steps.setMax(END / TICK, Math.min(steps.step, END / TICK));
    show();
  }

  function show() {
    dirty = true;
    if (!samples.length) return;
    const { step } = steps;
    const start = Math.max(0, step - SPAN / TICK);
    const time = step * TICK;
    const span = Math.max((step - start) * TICK, TICK);
    const speeds = samples[step].delivered.map((n, i) => (n - samples[start].delivered[i]) / span);
    parts.update(speeds.map((value, i) => ({ name: `Sender ${i + 1}`, value, color: COLORS[i], active: false })));
    const total = speeds.reduce((a, b) => a + b, 0);
    numbers.set({
      fairness: step ? tcpFairness(Float64Array.from(speeds)).toFixed(2) : "–",
      // A filled gap delivers several segments at once, which can look like more than the link carries.
      used: `${Math.min(100, Math.round(100 * total * SERVICE))}%`,
      queue: `${samples[step].queue} segments`,
      wait: `${Math.round(1000 * samples[step].queue * SERVICE)} ms`,
    });
    const drop = drops.findLast((d) => d.time <= time);
    if (time < LATER && count.value > 1) say("The first sender is alone. Its window grows until the queue is full, and a dropped segment makes it half as large.");
    else if (drop && time - drop.time < 0.4) say(`The queue was full, and sender ${drop.flow + 1} lost a segment. It makes its window half as large.`);
    else if (step === END / TICK) say(far.checked && count.value > 1 ? "The first sender has a longer round trip. It learns more slowly that there is room, so it gets less." : "Everyone adds one segment in each round trip, and takes away half after a loss. A large window loses more than a small one, so the parts become equal.");
    else say("Each window grows by about one segment per round trip. The queue takes what the link cannot carry at once.");
  }

  function draw() {
    const c = view.context;
    const time = steps.step * TICK;
    const [x0, x1] = [40, view.width - 12];
    const x = (t) => x0 + ((x1 - x0) * t) / END;
    const upper = { top: 24, bottom: 0.66 * view.height };
    const lower = { top: 0.66 * view.height + 42, bottom: view.height - 24 };
    // Slow start overshoots for a moment. The scale shows the saw teeth, and cuts off that peak.
    const usual = windows.flatMap((list) => list.filter(([t]) => t > 4).map(([, w]) => w));
    const most = Math.max(8, ...[usual.reduce((a, b) => Math.max(a, b), 0)]) * 1.1;
    const y = (window) => upper.bottom - (upper.bottom - upper.top) * Math.min(1, window / most);
    const q = (length) => lower.bottom - ((lower.bottom - lower.top) * length) / room.value;

    view.clear();
    const lines = view.width < 520 ? 20 : 10;
    for (let t = 0; t <= END; t += lines) {
      segment(c, x(t), upper.top, x(t), lower.bottom, colors.line, 1);
      write(c, `${t} s`, x(t), view.height - 10, { size: 11, weight: 400, color: colors.muted, align: t === END ? "right" : "center" });
    }
    const stepSize = most > 60 ? 20 : most > 25 ? 10 : 5;
    for (let w = 0; w <= most; w += stepSize) {
      segment(c, x0, y(w), x1, y(w), colors.line, 1);
      write(c, String(w), x0 - 7, y(w), { size: 11, weight: 400, align: "right", color: colors.muted });
    }
    write(c, "Window of each sender, in segments", x0, 11, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    write(c, "Queue, in segments", x0, lower.top - 17, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    write(c, String(room.value), x0 - 7, lower.top, { size: 11, weight: 400, align: "right", color: colors.muted });
    write(c, "0", x0 - 7, lower.bottom, { size: 11, weight: 400, align: "right", color: colors.muted });

    c.beginPath();
    c.moveTo(x(0), q(0));
    for (let i = 0; i <= steps.step; i++) c.lineTo(x(i * TICK), q(samples[i].queue));
    c.lineTo(x(time), q(0));
    c.fillStyle = fade(colors.muted, 0.45);
    c.fill();
    segment(c, x0, q(room.value), x1, q(room.value), colors.muted, 1, [6, 4]);
    segment(c, x0, lower.bottom, x1, lower.bottom, colors.muted, 1);
    for (const { time: t } of drops) if (t <= time) segment(c, x(t), lower.top - 5, x(t), lower.top + 3, colors.bad, 2);

    windows.forEach((list, i) => {
      c.beginPath();
      list.forEach(([t, w], k) => {
        if (t > time) return;
        k ? c.lineTo(x(t), y(w)) : c.moveTo(x(t), y(w));
      });
      c.strokeStyle = colors[COLORS[i]];
      c.lineWidth = 1.8;
      c.lineJoin = "round";
      c.stroke();
    });
    segment(c, x(time), upper.top, x(time), lower.bottom, colors.ink, 1);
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
