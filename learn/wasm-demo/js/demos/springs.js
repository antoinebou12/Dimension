// One mass on a spring, moved by three methods, next to the exact motion.

import { View, colors } from "../view.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const LANES = [
  ["explicit", "Explicit Euler", "s2"],
  ["symplectic", "Symplectic Euler", "s1"],
  ["implicit", "Implicit Euler and XPBD", "s3"],
];
const DURATION = 6;
/** Further away than this many times the first stretch, the motion counts as exploded. */
const EXPLODED = 3;
/** Points of the exact curve per second. */
const FINE = 200;

const seconds = (t) => (t < 0.1 ? `${digits(1000 * t)} ms` : `${digits(t)} s`);

export function mount(root, { springTrace, springExact, springStepLimit }) {
  const canvas = stage(root, "Three masses on springs, and curves of their places over time next to the exact curve", "tall");
  legend(root, [["muted", "Exact"], ...LANES.map(([, name, color]) => [color, name])]);
  const bar = controls(root);
  const stiffness = bar.slider("Stiffness", { min: 1, max: 3, step: 0.05, value: 2, format: (v) => `${digits(10 ** v)} N/m` }, () => build());
  const mass = bar.slider("Mass", { min: 0.2, max: 4, step: 0.1, value: 1, format: (v) => `${v} kg` }, () => build());
  const damping = bar.slider("Damping", { min: 0, max: 8, step: 0.1, value: 0, format: (v) => `${v} N·s/m` }, () => build());
  const step = bar.slider("Time step", { min: 5, max: 300, step: 5, value: 30, format: (v) => `${v} ms` }, () => build());
  bar.button("Start again", () => build());
  const numbers = readouts(root, {
    limit: "Limit for symplectic Euler",
    swing: "Time for one swing",
    explicit: "Explicit Euler explodes",
    symplectic: "Symplectic Euler explodes",
    implicit: "Implicit Euler explodes",
  });
  const say = caption(root);
  const view = new View(canvas, { flat: true });
  let traces = {};
  let exact = [];
  let ends = {};
  let time = 0;

  function build() {
    const [k, m, c, dt] = [10 ** stiffness.value, mass.value, damping.value, step.value / 1000];
    const count = Math.ceil(DURATION / dt);
    exact = springExact(m, k, c, 1 / FINE, DURATION * FINE);
    ends = {};
    for (const [id] of LANES) {
      traces[id] = springTrace(id, m, k, c, dt, count);
      const end = traces[id].findIndex((x) => Math.abs(x) > EXPLODED);
      if (end >= 0) ends[id] = end * dt;
    }
    const limit = springStepLimit("symplectic", m, k, c);
    const swing = 2 * Math.PI * Math.sqrt(m / k);
    numbers.set({
      limit: seconds(limit),
      swing: seconds(swing),
      ...Object.fromEntries(LANES.map(([id]) => [id, id in ends ? `after ${digits(ends[id], 2)} s` : "no"])),
    });
    say(dt > limit
      ? `The time step is longer than the limit of ${seconds(limit)}. Now symplectic Euler explodes too, but implicit Euler stays calm.`
      : c === 0
        ? `The time step is shorter than the limit of ${seconds(limit)}, so symplectic Euler keeps swinging. Explicit Euler adds energy in each step, and implicit Euler loses some.`
        : `The time step is shorter than the limit of ${seconds(limit)}. The damper takes energy away, which also helps explicit Euler.`);
    time = 0;
    view.dirty = true;
  }

  /** A wall, a zigzag and a box, with the mass at `x`. */
  function drawSpring(c, wall, x, y, color, alpha) {
    const coils = 9;
    c.globalAlpha = alpha;
    c.beginPath();
    c.moveTo(wall, y);
    for (let i = 0; i <= 2 * coils; i++) c.lineTo(wall + 6 + ((x - 22 - wall) * i) / (2 * coils), y + (i === 0 || i === 2 * coils ? 0 : i % 2 ? 7 : -7));
    c.lineTo(x - 10, y);
    c.strokeStyle = color;
    c.lineWidth = 1.5;
    c.lineJoin = "round";
    c.stroke();
    c.fillStyle = color;
    c.beginPath();
    c.roundRect(x - 11, y - 11, 22, 22, 4);
    c.fill();
    c.globalAlpha = 1;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    c.font = "600 13px system-ui, sans-serif";
    c.textAlign = "left";
    const lane = height / LANES.length;
    const left = Math.min(230, 0.36 * width);
    const [middle, reach] = [0.55 * left, 0.28 * left];
    const [x0, x1] = [left + 20, width - 14];
    const dt = step.value / 1000;
    LANES.forEach(([id, name, color], i) => {
      const y = (i + 0.56) * lane;
      const tall = 0.3 * lane;
      const trace = traces[id];
      if (i) {
        c.strokeStyle = colors.line;
        c.lineWidth = 1;
        c.beginPath();
        c.moveTo(0, i * lane);
        c.lineTo(width, i * lane);
        c.stroke();
      }
      // The spring, with the exact place in gray behind it.
      const now = Math.min(time / dt, trace.length - 1);
      const at = Math.floor(now);
      const place = trace[at] + (now - at) * ((trace[at + 1] ?? trace[at]) - trace[at]);
      const gone = id in ends && time >= ends[id];
      c.strokeStyle = colors.shape;
      c.lineWidth = 3;
      c.beginPath();
      c.moveTo(10, y - 18);
      c.lineTo(10, y + 18);
      c.stroke();
      const truth = exact[Math.min(Math.floor(time * FINE), exact.length - 1)];
      drawSpring(c, 10, middle + reach * truth, y, colors.shape, 0.6);
      if (!gone) drawSpring(c, 10, middle + reach * Math.max(-1.6, Math.min(1.5, place)), y, colors[color], 1);

      // The curves over time. They stop at the edge of the lane.
      const px = (t) => x0 + ((x1 - x0) * t) / DURATION;
      const py = (v) => y - tall * v;
      c.save();
      c.beginPath();
      c.rect(x0 - 5, i * lane + 1, x1 - x0 + 10, lane - 2);
      c.clip();
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.beginPath();
      c.moveTo(x0, y);
      c.lineTo(x1, y);
      c.stroke();
      c.strokeStyle = colors.muted;
      c.lineWidth = 1.5;
      c.beginPath();
      exact.forEach((v, k) => c.lineTo(px(k / FINE), py(v)));
      c.stroke();
      c.strokeStyle = colors[color];
      c.lineWidth = 2.5;
      c.beginPath();
      for (let k = 0; k <= at; k++) c.lineTo(px(k * dt), py(Math.max(-1e3, Math.min(1e3, trace[k]))));
      if (!gone) c.lineTo(px(Math.min(time, DURATION)), py(place));
      c.stroke();
      if (dt * (x1 - x0) > 8 * DURATION / 2) {
        // Long steps are visible one by one.
        c.fillStyle = colors[color];
        for (let k = 0; k <= at; k++) {
          c.beginPath();
          c.arc(px(k * dt), py(trace[k]), 3, 0, 7);
          c.fill();
        }
      }
      c.restore();
      const label = gone ? `${name}: exploded after ${digits(ends[id], 2)} s` : name;
      c.lineWidth = 4;
      c.lineJoin = "round";
      c.strokeStyle = colors.stage;
      c.strokeText(label, 10, i * lane + 20);
      c.fillStyle = gone ? colors.bad : colors.ink;
      c.fillText(label, 10, i * lane + 20);
    });
  }

  build();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (time < DURATION) {
        time = Math.min(time + dt, DURATION);
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
