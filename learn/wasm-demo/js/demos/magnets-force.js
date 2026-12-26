// Two magnets that hold still. Arrows show the force and the torque, and a plot shows how the force
// falls with the distance.

import { View, colors, draggable } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { drawMagnet } from "../magnet.js";
import { groups } from "../fields.js";
import { clamp } from "../math.js";

const TESLA = 1;
const RADIUS = 0.5;
/** Largest distance in centimeters. */
const FAR = 25;
/** Seconds for the trip at the start. */
const TRIP = 5;
/** Distance of an arrow from the middle of its magnet, in centimeters. */
const BESIDE = 0.95;
const DEGREE = Math.PI / 180;

/** Newtons with a useful unit. */
const newtons = (f) => (f >= 0.1 ? `${digits(f)} N` : `${digits(1000 * f)} mN`);

export function mount(root, { magnetPairForces, magnetForceCurve, magnetTouchingDistance, magnetForceSlope }) {
  const kind = choice(root, "Magnets", [["4", "Bars with four dipoles"], ["1", "Balls with one dipole"]], "4", () => move());
  const canvas = stage(root, "Two magnets with arrows for the force and the torque on each of them", "low");
  const chart = stage(root, "The force against the distance, both on logarithmic scales", "low");
  chart.style.marginTop = "0.75rem";
  legend(root, [["s3", "Force"], ["s2", "Torque"], ["s1", "Force of these magnets"], ["muted", "Two single dipoles: 1 / distance⁴"]]);
  const numbers = readouts(root, { force: "Force", slope: "Slope of the curve here", torque: "Torque on the second magnet", gap: "Gap" });
  const say = caption(root);
  const bar = controls(root);
  // The slider is logarithmic, because the force changes most when the magnets are close.
  const distance = bar.slider("Distance of the middles", { min: 0, max: 1, step: 0.005, value: 1, format: (t) => `${digits(FAR ** t)} cm` }, () => stop());
  const direction = bar.slider("Direction to the second magnet", { min: -90, max: 90, step: 5, value: 0, format: (a) => `${a}°`.replace("-", "−") }, () => stop());
  const angle = bar.slider("Turn the second magnet", { min: 0, max: 360, step: 5, value: 0, format: (a) => `${a}°` }, () => stop());
  const presets = h("div", { class: "controls" });
  root.append(presets);
  for (const [name, place] of [["North to south", [0.8, 0, 0]], ["North to north", [0.8, 0, 180]], ["Side by side", [0.7, 90, 180]], ["Across", [0.75, 0, 90]]]) {
    presets.append(h("button", { type: "button", onclick: () => {
      [distance.value, direction.value, angle.value] = place;
      stop();
    } }, name));
  }

  const view = new View(canvas, { flat: true, target: [10.5, 0, 0], fit: [15.5, 6.2] });
  const plot = new View(chart, { flat: true });
  let curve = [];
  let state = {};
  let trip = matchMedia("(prefers-reduced-motion: reduce)").matches ? TRIP : 0;
  let dirty = true;

  function stop() {
    trip = TRIP;
    move();
  }

  function move() {
    const balls = Number(kind.value);
    const [to, turn] = [direction.value * DEGREE, angle.value * DEGREE];
    const near = magnetTouchingDistance(balls, to, turn);
    const far = Math.max(near, FAR ** distance.value);
    if (far === near) distance.value = Math.log(near) / Math.log(FAR);
    const [x, y] = [far * Math.cos(to), far * Math.sin(to)];
    const [fx, fy, torque1, torque2, gap] = magnetPairForces(balls, TESLA, x, y, turn);
    const force = Math.hypot(fx, fy);
    state = { balls, x, y, turn, fx, fy, force, torques: [torque1, torque2], far };
    curve = groups(magnetForceCurve(balls, TESLA, to, turn, FAR, 90), 3);
    const slope = magnetForceSlope(balls, x, y, turn);
    numbers.set({
      force: newtons(force),
      slope: slope.toFixed(2).replace("-", "−"),
      torque: `${digits(Math.abs(torque2) < 1e-12 ? 0 : 1000 * Math.abs(torque2))} mN·m`,
      gap: `${Math.max(0, gap).toFixed(1)} cm`,
    });
    const along = (fx * x + fy * y) / far / (force || 1);
    say(balls === 1
      ? "A round magnet acts like one dipole, however close you get. So the curve is a straight line with the slope −4."
      : along < -0.95 ? `They attract each other. ${near === far ? "They touch, and here the force is largest." : ""}`
      : along > 0.95 ? "They push each other away. If they were free, the second one would turn around first and then come closer."
      : "The force does not point along the line between the magnets. Both forces are still equal and opposite, and the two torques make up for the shift.");
    dirty = true;
  }

  draggable(view, () => [{
    at: [state.x, state.y, 0], reach: 60, move: ([x, y]) => {
      const to = clamp(Math.atan2(y, Math.max(x, 0)), -Math.PI / 2, Math.PI / 2);
      direction.value = Math.round(to / DEGREE / 5) * 5;
      distance.value = clamp(Math.log(Math.max(1, Math.hypot(x, y))) / Math.log(FAR), 0, 1);
      stop();
    },
  }]);

  /** Arrows get longer by the same amount each time the force is ten times as strong. */
  const reach = (value, smallest) => clamp(1.1 + 0.95 * Math.log10(Math.max(value, 1e-12) / smallest), 0, 6.5);

  /** A bent arrow around a magnet, in the direction of its torque. */
  function drawTorque(x, y, torque, half) {
    if (Math.abs(torque) < 1e-9) return;
    const r = half + RADIUS + 0.55;
    const sweep = Math.sign(torque) * clamp(0.5 + 0.3 * Math.log10(Math.abs(torque) / 1e-7), 0.3, 2.4);
    const at = (t) => [x + r * Math.cos(t), y + r * Math.sin(t), 0];
    const from = Math.PI / 2 - sweep / 2;
    view.path(Array.from({ length: 25 }, (_, i) => at(from + (sweep * i) / 24)), colors.s2, 2.5, { lift: 1 });
    const tip = at(from + sweep);
    const s = Math.sign(torque);
    const tangent = from + sweep + (s * Math.PI) / 2;
    const head = (turn) => [tip[0] + 0.55 * Math.cos(tangent + turn), tip[1] + 0.55 * Math.sin(tangent + turn), 0];
    view.polygon([head(0), head(2.3), head(-2.3)], { fill: colors.s2, lift: 1 });
  }

  function draw() {
    const { balls, x, y, turn, fx, fy, force, torques, far } = state;
    const half = (balls - 1) * RADIUS;
    view.clear();
    view.line([0, 0, 0], [x, y, 0], colors.line, 1.5, { dash: [4, 4], lift: -1 });
    drawMagnet(view, [0, 0], 0, RADIUS, half);
    drawMagnet(view, [x, y], turn, RADIUS, half);
    drawTorque(0, 0, torques[0], half);
    drawTorque(x, y, torques[1], half);
    const size = reach(force, 1e-4) / (force || 1);
    // Beside the magnets, one arrow on each side, so that they do not cover each other.
    const [ox, oy] = [(-BESIDE * fy) / (force || 1), (BESIDE * fx) / (force || 1)];
    view.arrow([x + ox, y + oy, 0], [size * fx, size * fy, 0], colors.s3, 3.5, 3);
    view.arrow([-ox, -oy, 0], [-size * fx, -size * fy, 0], colors.s3, 3.5, 3);
    view.flush();

    plot.clear();
    const axes = new Plot(plot, { x: [0.9, FAR * 1.05], y: [-5, 2], log: true, box: [58, 24, -14, -38] });
    axes.axes({ x: "Distance of the middles in centimeters", y: "Newtons", xs: [1, 2, 5, 10, 20], ys: [-4, -2, 0], formatY: (e) => ({ "-4": "0.0001", "-2": "0.01", 0: "1" })[e] });
    const log = (v) => Math.log10(Math.max(v, 1e-9));
    axes.clip(() => {
      axes.line(curve.map(([r, , f]) => [r, log(f)]), colors.muted, 2, [6, 5]);
      axes.line(curve.map(([r, f]) => [r, log(f)]), colors.s1, 2.5);
      axes.dot([far, log(force)], 6, colors.s3);
    });
  }

  move();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (trip < TRIP) {
        // In from far away until the bars touch, and then a bit back.
        trip = Math.min(TRIP, trip + dt);
        const t = trip / TRIP;
        distance.value = t < 0.8 ? 1 - 0.57 * Math.sin((t / 0.8) * (Math.PI / 2)) : 0.43 + 0.6 * (t - 0.8);
        move();
      }
      if (dirty || view.dirty || plot.dirty) draw();
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
