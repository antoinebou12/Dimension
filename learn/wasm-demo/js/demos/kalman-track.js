// A thing moves in the plane. The filter only gets noisy measurements of its place, and some fail.

import { View, colors, fade } from "../view.js";
import { barChart } from "../chart.js";
import { strokePath } from "../fields.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

/** Seconds between two measurements, as in the binding. */
const TICK = 0.1;
/** Measurements that count for the errors, and those that stay visible. */
const [WARM, TRAIL] = [200, 50];
const REACH = [5.4, 3.3];
/** The slider for the pushes has the powers of ten, because small and large values matter alike. */
const push = (exponent) => 10 ** exponent;
const cm = (v) => (Number.isFinite(v) ? `${Math.round(100 * v)} cm` : "–");

export function mount(root, { KalmanTrack, kalmanPath }) {
  const mode = choice(root, "Who moves the dot", [["path", "It moves by itself"], ["hand", "You move it"]], "path", () => restart());
  const canvas = stage(root, "A dot moves in the plane, with noisy measurements around it. The filter draws its guess and an ellipse. Drag to move the dot, or use the arrow keys", "photo paint");
  canvas.tabIndex = 0;
  legend(root, [["ink", "The truth"], ["s2", "Measurements"], ["s3", "Simple mean"], ["s1", "Kalman filter, with its ellipse"]]);
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const say = caption(left);
  const bar = controls(left);
  const errors = [["Sensor error, left to right", 0.3], ["Sensor error, up and down", 0.7]].map(([name, value]) =>
    bar.slider(name, { min: 0.1, max: 1.5, step: 0.05, value, format: cm }, () => change()));
  const unrest = bar.slider("Pushes that the filter expects", { min: -1, max: 2, step: 0.05, value: 0.6, format: (e) => `${push(e).toPrecision(2)} m/s²` }, () => change());
  const missing = bar.slider("Lost measurements", { min: 0, max: 90, step: 5, value: 10, format: (v) => `${v}%` }, () => change());
  const count = bar.slider("Simple mean of the last", { min: 1, max: 20, value: 5 }, () => change());
  const covered = bar.toggle("Cover the sensor", false);
  const chart = barChart(side, { title: "Mean error of the last 20 seconds", format: cm });
  const numbers = readouts(side, { inside: "Truth inside of the ellipse", speed: "Guessed speed" });

  const view = new View(canvas, { flat: true, fit: REACH });
  let track = null;
  let clock = 0;
  let wait = 0;
  let truth = [0, 0];
  let target = [0, 0];
  let trail = [];
  let lost = 0;

  /** Starts the filter again. On its own path, 20 seconds are already over, so the errors are there at once. */
  function restart() {
    if (mode.value === "path") {
      truth = Array.from(kalmanPath(clock - WARM * TICK));
      begin();
      for (let i = WARM - 1; i >= 0; i--) {
        truth = Array.from(kalmanPath(clock - i * TICK));
        tick(false);
      }
    } else {
      target = truth;
      begin();
    }
  }

  function begin() {
    track?.free();
    track = new KalmanTrack(...truth);
    trail = [];
    settings();
  }

  function settings() {
    track.setAverage(count.value);
    track.set(errors[0].value, errors[1].value, push(unrest.value), missing.value / 100);
  }

  function change() {
    if (mode.value === "path") restart();
    else settings();
  }

  function tick(hidden) {
    const [seen, zx, zy, mx, my, , , gx, gy, vx, vy, long, short, dx, dy] = track.tick(...truth, hidden);
    trail.push({ truth, seen: seen > 0, measured: [zx, zy], mean: [mx, my], guess: [gx, gy], speed: [vx, vy], radii: [long, short], angle: Math.atan2(dy, dx) });
    if (trail.length > TRAIL) trail.shift();
    lost = seen ? 0 : lost + 1;
  }

  // The reader pulls the dot: it follows the pointer with a limited speed, like a thing with a mass.
  let pressed = false;
  const inside = ([x, y]) => [[x, REACH[0]], [y, REACH[1]]].map(([v, most]) => Math.max(0.3 - most, Math.min(most - 0.3, v)));
  const take = () => {
    if (mode.value === "hand") return;
    mode.value = "hand";
    restart();
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    pressed = true;
    take();
    target = inside(view.unproject(e, [0, 0, 0]));
  });
  canvas.addEventListener("pointermove", (e) => pressed && (target = inside(view.unproject(e, [0, 0, 0]))));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (pressed = false));
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: [-0.4, 0], ArrowRight: [0.4, 0], ArrowUp: [0, 0.4], ArrowDown: [0, -0.4] }[e.key];
    if (!step) return;
    e.preventDefault();
    take();
    target = inside([target[0] + step[0], target[1] + step[1]]);
  });

  function move(dt) {
    if (mode.value === "path") {
      truth = Array.from(kalmanPath(clock));
      return;
    }
    const way = [target[0] - truth[0], target[1] - truth[1]];
    const far = Math.hypot(...way);
    const step = Math.min(6 * dt, far * (1 - Math.exp(-7 * dt)));
    if (far > 1e-6) truth = truth.map((v, i) => v + (way[i] * step) / far);
  }

  function draw() {
    view.clear();
    const c = view.context;
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    for (let x = -Math.floor(REACH[0]); x <= REACH[0]; x++) {
      const [px] = view.project([x, 0, 0]);
      c.moveTo(px, 0);
      c.lineTo(px, view.height);
    }
    for (let y = -Math.floor(REACH[1]); y <= REACH[1]; y++) {
      const [, py] = view.project([0, y, 0]);
      c.moveTo(0, py);
      c.lineTo(view.width, py);
    }
    c.stroke();

    const last = trail.at(-1);
    trail.forEach(({ seen, measured }, i) => {
      if (seen) view.dot([...measured, 0], 3.5, fade(colors.s2, 0.15 + (0.85 * (i + 1)) / trail.length), { ring: false, lift: 1 });
    });
    const line = (name, color, width, lift, dash) => strokePath(view, trail.map((t) => t[name]), color, width, { lift, dash });
    line("mean", colors.s3, 2, 2);
    line("truth", colors.ink, 2, 3, [2, 5]);
    line("guess", colors.s1, 3, 4);
    if (last) {
      const [x, y, , k] = view.project([...last.guess, 0]);
      view.push(5, () => {
        c.beginPath();
        // Two standard deviations. The angle turns the other way, because y points down here.
        c.ellipse(x, y, 2 * last.radii[0] * k, 2 * last.radii[1] * k, -last.angle, 0, 2 * Math.PI);
        c.fillStyle = fade(colors.s1, 0.18);
        c.fill();
        c.strokeStyle = colors.s1;
        c.lineWidth = 2;
        c.stroke();
      });
      view.dot([...last.mean, 0], 5, colors.s3, { lift: 6 });
      view.dot([...last.guess, 0], 6, colors.s1, { lift: 7 });
      if (last.seen) view.dot([...last.measured, 0], 5, colors.s2, { lift: 6 });
    }
    view.dot([...truth, 0], 8, colors.ink, { lift: 8 });
    view.flush();
  }

  function report() {
    const [raw, mean, filter, inside, ticks] = track.errors();
    chart.update([
      { name: "Measurements", value: raw, color: "s2" },
      { name: "Simple mean", value: mean, color: "s3" },
      { name: "Kalman filter", value: filter, color: "s1" },
    ]);
    const last = trail.at(-1);
    numbers.set({ inside: ticks ? `${Math.round(100 * inside)}%` : "–", speed: last ? `${Math.hypot(...last.speed).toFixed(1)} m/s` : "–" });
    if (lost >= 3) say("No measurement arrives. The filter lets its guess go on straight ahead, and the ellipse grows with every moment.");
    else if (ticks < 50) say("The filter starts. Move the dot for a few seconds, and compare the three errors.");
    else if (inside < 0.6) say("The filter trusts its model too much. It thinks that the dot goes straight on, so it is late in every curve, and the ellipse is far too small.");
    else if (filter > 0.85 * raw) say("The filter expects strong pushes at any time. So it believes nearly every measurement, and it shakes with them.");
    else if (filter < mean) say("The filter is closer to the truth than the measurements and than their mean, because it knows that things move on.");
    else say("With these settings, the simple mean is better than the filter.");
  }

  restart();
  report();
  return {
    redraw: report,
    frame(dt) {
      clock += dt;
      wait += dt;
      move(dt);
      if (wait >= TICK) {
        wait = Math.min(wait - TICK, TICK);
        tick(covered.checked);
        report();
      }
      draw();
    },
  };
}
