// Three clouds of points in space, and the ellipsoids that EM fits to them.

import { View, colors, mix } from "../view.js";
import { caption, controls, digits, player, readouts, stage } from "../ui.js";
import { blend, groupColors } from "../clusters.js";

/** Circles on a ball with the radius 1: through the poles, and around them. */
const CIRCLES = [];
for (const turn of [0, 1, 2, 3]) {
  const [s, c] = [Math.sin((turn * Math.PI) / 4), Math.cos((turn * Math.PI) / 4)];
  CIRCLES.push((t) => [Math.sin(t) * c, Math.cos(t), Math.sin(t) * s]);
}
for (const height of [-0.6, 0, 0.6]) {
  const radius = Math.sqrt(1 - height * height);
  CIRCLES.push((t) => [radius * Math.cos(t), height, radius * Math.sin(t)]);
}
const RINGS = CIRCLES.map((circle) => Array.from({ length: 33 }, (_, i) => circle((i * Math.PI) / 16)));

export function mount(root, { MixtureTrace, mixtureExample, kmeansStart }) {
  const canvas = stage(root, "A cloud of points in space with an ellipsoid for each bell. Drag to turn it", "tall");
  const steps = player(root, { label: "Step", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const wanted = bar.slider("Bells", { min: 1, max: 5, value: 3 }, () => begin());
  bar.button("Another start", () => {
    seed += 1;
    begin();
  });
  const turning = bar.toggle("Turn", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  const numbers = readouts(root, { round: "Round", weights: "Weights of the bells", gain: "Log-likelihood since the start" });

  const view = new View(canvas, { fit: [1.9, 1.35], yaw: 0.5, pitch: 0.35 });
  const points = mixtureExample("space");
  const cloud = Array.from({ length: points.length / 3 }, (_, i) => Array.from(points.subarray(3 * i, 3 * i + 3)));
  let seed = 4;
  let trace = null;
  /** The bells on the screen, which glide to their new shape, and the colors of the points. */
  let shown = null;
  let goal = null;
  let shares = null;
  let dirty = true;

  function begin() {
    trace?.free();
    trace = new MixtureTrace(points, 3, kmeansStart(points, 3, wanted.value, seed, true));
    shown = null;
    steps.restart();
    steps.setMax(2 * trace.rounds - 1);
    dirty = true;
  }

  function read() {
    const { step } = steps;
    const round = step ? Math.floor((step - 1) / 2) : 0;
    const moved = step > 0 && step % 2 === 0;
    const asked = trace.bells(round);
    shares = step ? asked.shares(points) : null;
    asked.free();
    const bells = trace.bells(moved ? round + 1 : round);
    goal = { means: Array.from(bells.means()), factors: Array.from(bells.factors()) };
    numbers.set({
      round: step ? `${round + 1} of ${trace.rounds}` : "–",
      weights: Array.from(bells.weights(), (w) => `${Math.round(100 * w)}%`).join(", "),
      gain: step ? `+${digits(trace.logLikelihood(round) - trace.logLikelihood(0), 4)}` : "–",
    });
    bells.free();
    if (!step) say("The start: equal balls on some of the points.");
    else if (moved) say("M step: each ellipsoid moves, turns and stretches to fit its points.");
    else if (round < trace.rounds - 1) say("E step: each point takes the colors of the bells that it may belong to.");
    else say(`Ready after ${round + 1} rounds. The points came from three bells with 40%, 35% and 25% of them.`);
  }

  function draw() {
    const palette = groupColors();
    view.clear();
    cloud.forEach((place, i) => {
      const [x, y, z, k] = view.project(place);
      const color = shares ? blend(palette, shares, i, wanted.value) : colors.muted;
      const size = (2.2 * k) / view.scale;
      view.push(z, (c) => {
        c.beginPath();
        c.arc(x, y, size, 0, 7);
        c.fillStyle = color;
        c.fill();
      });
    });
    for (let j = 0; j < wanted.value; j++) {
      const mean = shown.means.slice(3 * j, 3 * j + 3);
      const factor = shown.factors.slice(9 * j, 9 * j + 9);
      // Two standard deviations from the middle.
      const onBell = (p) => mean.map((m, row) => m + 2 * (factor[3 * row] * p[0] + factor[3 * row + 1] * p[1] + factor[3 * row + 2] * p[2]));
      const color = mix(palette[j], colors.ink, 0.25);
      for (const ring of RINGS) view.path(ring.map(onBell), color, 1.4);
    }
    view.flush();
  }

  canvas.addEventListener("pointerdown", () => (turning.checked = false));
  canvas.addEventListener("keydown", (e) => e.key.startsWith("Arrow") && (turning.checked = false));
  begin();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty) read();
      shown ??= goal;
      let far = 0;
      shown = Object.fromEntries(["means", "factors"].map((key) => [key, shown[key].map((v, i) => {
        const left = goal[key][i] - v;
        far = Math.max(far, Math.abs(left));
        return Math.abs(left) < 0.001 ? goal[key][i] : v + left * (1 - Math.exp(-12 * dt));
      })]));
      if (turning.checked) view.turn(0.25 * dt, 0);
      if (dirty || far || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
