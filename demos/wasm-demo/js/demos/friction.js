// A block on ground that tilts, with all forces, the friction cone, and friction against the pull.

import { View, colors, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";
import { axisAngle, mulAdd } from "../math.js";

/** Half of the length of the ground, and where the block starts, in meters. */
const LENGTH = 1.6;
const START = -0.75;
const BLOCK = [0.3, 0.2, 0.25];
/** Meters on the picture for one newton. */
const NEWTON = 0.082;
/** Seconds that the block stays at the end of the ground. */
const PAUSE = 0.7;

const signed = (v, n = 2) => (Math.abs(v) < 0.5 * 10 ** -n ? 0 : v).toFixed(n).replace("-", "−");

export function mount(root, { FrictionSlope }) {
  const canvas = stage(root, "A block on tilted ground in 3D, with arrows for all forces and the friction cone", "tall");
  const chart = stage(root, "Friction against the pull along the ground", "low");
  chart.style.marginTop = "0.75rem";
  legend(root, [["s2", "Weight"], ["low", "Rope"], ["s1", "Push of the ground, straight up from it"], ["s3", "Friction"], ["ink", "Both together, inside of the cone while the block rests"]]);
  const say = caption(root);
  const bar = controls(root);
  const angle = bar.slider("Angle of the ground", { min: 0, max: 45, step: 0.5, value: 0, format: (v) => `${v.toFixed(1)}°` }, () => byHand());
  const rope = bar.slider("Pull of the rope", { min: 0, max: 12, step: 0.1, value: 0, format: (v) => `${v.toFixed(1)} N` }, () => byHand());
  const resting = bar.slider("Static friction μₛ", { min: 0.05, max: 1, step: 0.05, value: 0.5, format: (v) => v.toFixed(2) }, () => byHand());
  const sliding = bar.slider("Kinetic friction μₖ", { min: 0, max: 1, step: 0.05, value: 0.35, format: (v) => v.toFixed(2) }, () => byHand());
  bar.button("Tilt slowly", () => {
    [angle.value, rope.value] = [0, 0];
    restart("angle");
  });
  bar.button("Pull slowly", () => {
    [angle.value, rope.value] = [0, 0];
    restart("rope");
  });
  bar.button("Back to the start", () => {
    trip = null;
    toStart();
  });
  const numbers = readouts(root, { state: "The block", slip: "It lets go at", pull: "Pull along the ground", friction: "Friction", lean: "Push of the ground leans by" });

  const view = new View(canvas, { target: [0, 0.25, 0], fit: [1.75, 1.15], yaw: 0.35, pitch: 0.2 });
  const plot = new View(chart, { flat: true });
  const scene = new FrictionSlope();
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  /** Which slider moves by itself, and its exact value. The slider itself only knows whole steps. */
  let trip = null;
  let moving = 0;
  let state = {};
  let curve = [];
  let waiting = 0;
  let wasSliding = false;
  let dirty = true;

  function byHand() {
    trip = null;
    apply();
  }

  function apply() {
    // Friction at rest is never smaller than friction of a thing that slides.
    if (sliding.value > resting.value) sliding.value = resting.value;
    scene.set(resting.value, sliding.value, angle.value, rope.value);
    curve = groups(scene.curve(14, 1401), 2);
    read();
  }

  function toStart() {
    scene.put(START);
    waiting = 0;
    apply();
  }

  function restart(slider) {
    [trip, moving] = [slider, 0];
    toStart();
  }

  function read() {
    const [place, velocity, press, pull, friction, slip] = scene.state();
    state = { place, velocity, press, pull, friction, slides: velocity !== 0 };
    const lean = (Math.atan2(Math.abs(friction), press) * 180) / Math.PI;
    numbers.set({
      state: state.slides ? `slides at ${Math.abs(velocity).toFixed(1)} m/s` : "rests",
      slip: `${slip.toFixed(1)}°`,
      pull: `${signed(pull)} N`,
      friction: `${signed(Math.abs(friction))} N`,
      lean: `${lean.toFixed(1)}°`,
    });
    say(!state.slides
      ? "The block rests. Friction is exactly as large as the pull along the ground, so both cancel out."
      : Math.abs(friction) < pull - 1e-6
        ? "The block slides. Friction has dropped to its smaller, constant value, and the rest of the pull makes the block faster."
        : "The block slides, but friction is now larger than the pull. So the block gets slower and stops.");
    dirty = true;
  }

  function drawScene() {
    view.clear();
    const { place, press, friction } = state;
    const tilt = (angle.value * Math.PI) / 180;
    const turn = axisAngle([0, 0, 1], -tilt);
    const down = [Math.cos(tilt), -Math.sin(tilt), 0];
    const up = [Math.sin(tilt), Math.cos(tilt), 0];
    const at = (along, above, side = 0) => [along * down[0] + above * up[0], along * down[1] + above * up[1], side];
    view.box(at(0, -0.05), [LENGTH, 0.05, 0.5], turn, mix(colors.shape, colors.stage, 0.3), { outline: colors.line });
    view.box(at(place, BLOCK[1]), BLOCK, turn, mix(colors.shape, colors.s1, 0.25), { alpha: 0.75, outline: colors.muted });

    // The cone of all pushes that the ground can give before the block lets go.
    const foot = at(place, 0);
    const high = 1.02 * press * NEWTON;
    const wide = high * resting.value;
    const rim = Array.from({ length: 49 }, (_, i) => {
      const t = (i * Math.PI) / 24;
      return mulAdd(at(place + wide * Math.cos(t), high), [0, 0, 1], wide * Math.sin(t));
    });
    for (let i = 0; i < 48; i++) view.polygon([foot, rim[i], rim[i + 1]], { fill: fade(colors.muted, 0.045), lift: 50 });
    view.path(rim, colors.muted, 1.5, { lift: 60 });
    for (const i of [0, 24]) view.line(foot, rim[i], colors.muted, 1.5, { lift: 60 });

    const arrow = (from, [along, above], color, width, name, [dx, dy]) => {
      const vector = [along * down[0] + above * up[0], along * down[1] + above * up[1], 0];
      const long = Math.hypot(...vector) * NEWTON;
      if (long < 0.02) return;
      view.arrow(from, vector.map((v) => v * NEWTON), color, width, 100);
      view.text(mulAdd(from, vector, NEWTON), name, { color, dx, dy });
    };
    const middle = at(place, BLOCK[1]);
    const weight = 9.81;
    view.arrow(middle, [0, -weight * NEWTON, 0], colors.s2, 3, 100);
    view.text(mulAdd(middle, [0, -weight * NEWTON, 0], 1), "weight", { color: colors.s2, dx: 10, dy: 0 });
    arrow(foot, [0, press], colors.s1, 3, "push", [10, -4]);
    arrow(foot, [friction, 0], colors.s3, 3.5, "friction", [-62, 4]);
    if (Math.abs(friction) > 0.05) arrow(foot, [friction, press], colors.ink, 2.5, "", [0, 0]);
    if (rope.value > 0) arrow(at(place + BLOCK[0], BLOCK[1]), [rope.value, 0], colors.low, 3, "rope", [6, -8]);
    view.flush();
  }

  function drawChart() {
    plot.clear();
    const { pull, press, friction, slides } = state;
    const most = Math.max(6, 1.25 * resting.value * press);
    const axes = new Plot(plot, { x: [0, Math.min(14, 1.9 * most)], y: [0, most], box: [48, 26, -16, -38] });
    axes.axes({ x: "Pull along the ground in newtons", y: "Friction in newtons" });
    axes.clip(() => {
      axes.line(curve, colors.s3, 2.5);
      axes.dot([pull, Math.abs(friction)], 6, slides ? colors.s2 : colors.s3);
    });
    const [still, moving] = [resting.value * press, sliding.value * press];
    axes.label(axes.px(still) + 10, axes.py(still) + 5, "lets go", { light: true, color: colors.muted });
    if (still - moving > 0.4) axes.label(axes.right - 4, axes.py(moving) + 16, "slides", { light: true, color: colors.muted, align: "right" });
  }

  if (calm) {
    angle.value = 20;
    toStart();
    scene.advance(0.01);
    read();
  } else {
    restart("angle");
  }
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (trip && !state.slides && !waiting) {
        const [slider, speed, most] = trip === "angle" ? [angle, 9, 45] : [rope, 2, 12];
        moving = Math.min(most, moving + speed * dt);
        slider.value = moving;
        apply();
      }
      if (state.place < LENGTH - BLOCK[0]) {
        scene.advance(dt);
        const before = state;
        read();
        dirty = state.slides || wasSliding || before.friction !== state.friction;
        wasSliding = state.slides;
      } else {
        // The end of the ground. The block goes back to its start, and the ground becomes flatter.
        waiting += dt;
        if (waiting > PAUSE) {
          if (trip === "angle") angle.value = 20;
          if (trip === "rope") rope.value = 3;
          trip = null;
          toStart();
        }
      }
      if (dirty || view.dirty || plot.dirty) {
        drawScene();
        drawChart();
      }
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
