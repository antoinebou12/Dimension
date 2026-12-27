// One joint at a time, with the motions that it allows.

import { View, colors, fade } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { JointScene, gap, pin, pullable } from "../joint-scene.js";
import { Solids } from "../solids.js";
import { boltShape, boxShape, circle, diskShape, rodShape } from "../shapes.js";
import { add, axisAngle, multiply, rotate, scale, sub } from "../math.js";

const FRAME = 1 / 60;
const PIN = [0, 1, 0];
const SLOPE = -0.35;
const RAIL = [Math.cos(SLOPE), Math.sin(SLOPE), 0];
const [UP, DOWN] = [[0, 1, 0], [0, -1, 0]];
/** Below the bodies and above the floor. */
const BEHIND = { lift: -5e3 };
/** Turns the z axis of a mesh up. */
const STANDING = axisAngle([1, 0, 0], -Math.PI / 2);
const LEAD = 0.15;
const CONE = 1.05;
const signed = (n) => String(Math.round(n)).replace("-", "−");
const degrees = (radians) => `${signed((180 / Math.PI) * radians)}°`;
const centimeters = (meters) => `${signed(100 * meters)} cm`;

const hook = (scene) => scene.box([0, 1.12, 0], [0.15, 0.08, 0.15], 0);

/** A cone that a joint allows: its rim, and the axis of the body inside of it. */
function drawCone(view, place, axis, own, size) {
  // Any direction that is not along the axis gives a side of the cone.
  const [x, y, z] = axis;
  const across = Math.abs(z) < 0.9 ? [y, -x, 0] : [0, z, -y];
  const side = rotate(axisAngle(across, size), axis);
  const rim = Array.from({ length: 49 }, (_, i) => add(place, scale(rotate(axisAngle(axis, (i * Math.PI) / 24), side), 0.62)));
  view.path(rim, colors.s2, 1.5, BEHIND);
  for (let i = 0; i < 48; i += 6) view.line(place, rim[i], fade(colors.s2, 0.5), 1, BEHIND);
  view.line(place, add(place, scale(own, 0.62)), colors.s2, 2, { lift: 20 });
}

/** The part of a line that a sliding body may use. */
function drawRail(view, axis, half) {
  view.line(add(PIN, scale(axis, -0.95)), add(PIN, scale(axis, 0.95)), colors.shape, 6, BEHIND);
  const ends = [-half, half].map((s) => add(PIN, scale(axis, s)));
  const up = [-axis[1] * 0.16, axis[0] * 0.16, 0];
  view.line(...ends, colors.s2, 2, BEHIND);
  for (const p of ends) view.line(sub(p, up), add(p, up), colors.s2, 4, BEHIND);
}

/**
 * All joints. `free` counts the turns and the ways that are left. `build` returns the number of the joint,
 * and `draw` shows what it allows.
 */
const KINDS = {
  ball: {
    name: "Ball", free: "3 turns", limit: { max: 170, value: 60, unit: "°" },
    text: "A ball joint keeps two points together, like the hook of a trailer. The body can turn in every direction, up to the edge of the cone.",
    build(scene) {
      const rod = scene.rod([[0, 0.94, 0], [0, 0.45, 0]], 0.06, 2);
      return scene.lab.connect(hook(scene), rod, "ball", PIN, DOWN, [0, 1]);
    },
    push: (lab, body) => lab.kick(body, [1.1, 0, 0.8], [-2.5, 0, 3.5]),
    draw(view, { place, axis, own, size }) {
      pin(view, place);
      drawCone(view, place, axis, own, size);
    },
  },
  shoulder: {
    name: "Shoulder", free: "3 turns", limit: { max: 170, value: 40, unit: "°" },
    text: "Your arm can swing far to the side and hardly to the back, and it can not twist around itself without end. So a shoulder has a cone that looks to the side, and limits for the twist. Watch the flat hand.",
    build(scene) {
      const body = scene.box([-0.19, 1, 0], [0.1, 0.22, 0.13], 0);
      const arm = scene.rod([[0, 0.93, 0], [0, 0.55, 0]], 0.05, 2);
      scene.dress(arm, [{ mesh: rodShape(0.19, 0.05), color: "s1" }, { mesh: boxShape([0.08, 0.02, 0.07]), color: "s1", at: [0.29, 0, 0] }]);
      return scene.lab.connectSides(body, arm, "shoulder", [...PIN, ...PIN], [0.9, -0.6, 0, ...DOWN], [-1, 1, CONE]);
    },
    push: (lab, body) => lab.kick(body, [0.9, 0, 0.9], [-3.5, 9, 3.5]),
    reading: (lab, joint) => `${degrees(lab.turned(joint))} twist`,
    draw(view, { place, axis, own }) {
      pin(view, place);
      drawCone(view, place, axis, own, CONE);
    },
  },
  universal: {
    name: "Universal", free: "2 turns",
    text: "Two hinges at a right angle. The body swings in every direction, but it can not turn around its own axis. So this joint passes a turn on, even around a corner: cars use it in their shafts.",
    build(scene) {
      const paddle = scene.box([0, 0.68, 0], [0.17, 0.24, 0.02], 2);
      scene.dress(paddle, [{ mesh: rodShape(0.13, 0.03), color: "s1", at: [0, 0.12, 0], turn: axisAngle([0, 0, 1], Math.PI / 2) }, { mesh: boxShape([0.17, 0.15, 0.02]), color: "s1", at: [0, -0.1, 0] }]);
      return scene.lab.connect(hook(scene), paddle, "universal", PIN, DOWN, [0, 0]);
    },
    push: (lab, body) => lab.kick(body, [1.0, 0, 0.6], [-2, 3, 3.2]),
    draw(view, { place, turn }) {
      pin(view, place, [1, 0, 0], 0.1);
      pin(view, place, rotate(turn, [0, 0, 1]), 0.1);
    },
  },
  hinge: {
    name: "Hinge", free: "1 turn", limit: { max: 170, value: 60, unit: "°" }, motor: { unit: "rad/s", scale: 1 },
    text: "A hinge also keeps two axes parallel, like at a door. One turn is left. The orange lines show the limits, and the motor turns the arm against its weight.",
    build(scene) {
      const post = scene.box([-0.16, 0.95, 0], [0.08, 0.2, 0.15], 0);
      const arm = scene.box([0.34, 1, 0], [0.28, 0.04, 0.14], 2);
      return scene.lab.connect(post, arm, "hinge", PIN, [0, 0, 1], [0, 0]);
    },
    push: (lab, body) => lab.kick(body, [0, 0.34 * 3, 0], [0, 0, 3]),
    draw(view, { place, axis, size }) {
      pin(view, place, axis, 0.2);
      const at = (angle) => add(place, scale([Math.cos(angle), Math.sin(angle), 0], 0.72));
      const arc = Array.from({ length: 41 }, (_, i) => at(-size + (size * i) / 20));
      view.polygon([place, ...arc], { fill: fade(colors.s2, 0.1), ...BEHIND });
      view.path(arc, colors.s2, 1.5, BEHIND);
      for (const end of [-size, size]) view.line(place, at(end), colors.s2, 2, BEHIND);
    },
  },
  slider: {
    name: "Slider", free: "1 way", limit: { max: 60, value: 50, unit: " cm" }, motor: { unit: "× 25 cm/s", scale: 0.25 },
    text: "A slider lets the body move along one axis, like a drawer, and stops every turn. The orange marks show the limits, and the motor pushes the box up the rail.",
    build(scene) {
      const wall = scene.box([-0.85, 1 - 0.85 * Math.tan(SLOPE), 0], [0.05, 0.25, 0.25], 0);
      return scene.lab.connect(wall, scene.box(PIN, [0.13, 0.1, 0.14], 2), "slider", PIN, RAIL, [0, 0]);
    },
    push: (lab, body) => lab.kick(body, scale(RAIL, -1.5), [0, 0, 0]),
    draw: (view, { size }) => drawRail(view, RAIL, size),
  },
  cylinder: {
    name: "Cylinder", free: "1 turn, 1 way", limit: { max: 60, value: 50, unit: " cm" },
    text: "Like a ring on a pole: the body moves along the axis and turns around it, and both have nothing to do with each other.",
    build(scene) {
      const wall = scene.box([-0.85, 1 - 0.85 * Math.tan(SLOPE), 0], [0.05, 0.25, 0.25], 0);
      const ring = scene.box(PIN, [0.12, 0.12, 0.12], 2);
      // First from the z axis to the x axis, and then down the slope.
      const turn = multiply(axisAngle([0, 0, 1], SLOPE), axisAngle([0, 1, 0], Math.PI / 2));
      scene.dress(ring, [{ mesh: diskShape(circle(0.14, 8), 0.1), color: "s1", turn }]);
      return scene.lab.connect(wall, ring, "cylinder", PIN, RAIL, [0, 0]);
    },
    push: (lab, body) => lab.kick(body, scale(RAIL, -1.5), scale(RAIL, 7)),
    draw: (view, { size }) => drawRail(view, RAIL, size),
  },
  screw: {
    name: "Screw", free: "1 turn with its way", limit: { max: 40, value: 35, unit: " cm" },
    text: `A nut on a bolt also moves and turns, but one decides the other: ${100 * LEAD} cm for each full turn. That makes the nut fall slowly, because its weight has to turn it as well.`,
    build(scene) {
      const bolt = scene.box([0, 0.48, 0], [0.2, 0.03, 0.2], 0);
      scene.dress(bolt, [{ mesh: boxShape([0.2, 0.03, 0.2]), color: "shape" }, { mesh: boltShape(0.05, 0.5, LEAD), color: "shape", at: [0, 0.52, 0], turn: STANDING }]);
      const nut = scene.box(PIN, [0.12, 0.05, 0.12], 2);
      scene.dress(nut, [{ mesh: diskShape(circle(0.15, 6), 0.06), color: "s1", turn: STANDING }]);
      return scene.lab.connect(bolt, nut, "screw", PIN, UP, [0, 0, LEAD]);
    },
    push: (lab, body) => lab.kick(body, [0, (LEAD * 30) / (2 * Math.PI), 0], [0, 30, 0]),
    draw(view, { size }) {
      for (const y of [1 - size - 0.06, 1 + size + 0.06]) view.line([-0.2, y, 0], [0.2, y, 0], colors.s2, 3, BEHIND);
    },
  },
  plane: {
    name: "Plane", free: "1 turn, 2 ways",
    text: "The body slides on a plane and turns on it, but it can not leave it: not up, and not down behind the edge of the table. In a simulation of a magnet board or an air hockey table, this joint saves all the contacts.",
    build(scene) {
      const table = scene.box([0, 0.75, 0], [0.6, 0.02, 0.45], 0);
      const puck = scene.box([-0.25, 0.81, 0.1], [0.12, 0.04, 0.12], 2);
      return scene.lab.connect(table, puck, "plane", [0, 0.77, 0], UP, [0, 0]);
    },
    push: (lab, body) => lab.kick(body, [0.7, 0, -0.3], [0, 6, 0]),
    drag: 1,
    draw: (view) => view.floor(1, 0.2, 0.77),
  },
  distance: {
    name: "Rope", free: "3 turns, 3 ways", limit: { min: 10, max: 70, value: 55, unit: " cm" },
    text: "A rope only acts when it is tight: it limits the distance of two points, and allows everything below. If the smallest and the largest distance are the same, it is a rod that also pushes.",
    build(scene) {
      const ball = scene.ball([0.2, 1.0, 0], 0.09, 2, "s1");
      return scene.lab.connectSides(hook(scene), ball, "distance", [0, 1.04, 0, 0.2, 1.0, 0], [...UP, ...UP], [0, 1]);
    },
    push: (lab, body) => lab.kick(body, [1.2, 2.2, 0.8], [0, 0, 0]),
    limits: (size) => [0, size],
    draw(view, { points: [a, b], size }) {
      const near = Math.hypot(...sub(b, a));
      const sag = Math.min(0.5 * size, Math.sqrt(0.375 * Math.max(0, size * size - near * near)));
      const at = (t) => [0, 1, 2].map((k) => a[k] + t * (b[k] - a[k]) - (k === 1 ? 4 * sag * t * (1 - t) : 0));
      view.path(Array.from({ length: 25 }, (_, i) => at(i / 24)), colors.s2, 4, { lift: 20 });
    },
  },
  fixed: {
    name: "Fixed", free: "none",
    text: "A fixed joint stops every motion between the two parts, so they swing like one body. The hook above them is a ball joint.",
    build(scene) {
      const rod = scene.rod([[0, 0.93, 0], [0, 0.46, 0]], 0.05, 1);
      const foot = scene.box([0.2, 0.4, 0], [0.25, 0.06, 0.12], 1);
      scene.lab.connect(hook(scene), rod, "ball", PIN, DOWN, [0, Math.PI]);
      return scene.lab.connect(rod, foot, "fixed", [0, 0.46, 0], DOWN, [0, 0]);
    },
    push: (lab, body) => lab.kick(body, [1.1, 0, 0.8], [-2.5, 0, 3.5]),
    draw: (view, { place }) => pin(view, place, [1, 0, 0], 0.08),
  },
};

export function mount(root, { JointLab }) {
  const kind = choice(root, "Joint", Object.entries(KINDS).map(([id, k]) => [id, k.name]), "hinge", () => restart());
  const canvas = stage(root, "A body that hangs on a joint. Pull it with the pointer, or drag beside it to turn the view.");
  legend(root, [["s1", "Body"], ["shape", "Fixed in space"], ["s2", "Joint and its limits"]]);
  const say = caption(root);
  const bar = controls(root);
  // The formats need the kind, which changes while the sliders stay.
  const now = () => KINDS[kind?.value ?? "hinge"];
  const isWay = () => now().limit?.unit === " cm";
  const limit = bar.slider("Limit", { min: 0, max: 170, step: 5, value: 60, format: (v) => (now().limit ? `${v}${now().limit.unit}` : "none") }, () => settings());
  const speed = bar.slider("Motor", { min: -4, max: 4, step: 0.5, value: 0, format: (v) => (v && now().motor ? `${v} ${now().motor.unit}` : "off") }, () => settings());
  bar.button("Give it a push", () => push());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { free: "Free motions", reading: "Angle or distance", error: "Gap at the joint", time: "Computing time for a picture" });
  const view = new View(canvas, { target: [0, 0.88, 0], fit: [1.1, 0.74], yaw: 0.5, pitch: 0.2 });
  const solids = new Solids(view);
  const watch = new Stopwatch();
  let scene = null;
  let joint = 0;
  let free = 0;
  let size = 0;

  function restart() {
    scene?.free();
    scene = new JointScene(JointLab, solids);
    joint = now().build(scene);
    free = scene.bodies.findIndex((body) => body.mass > 0);
    scene.lab.setSteps(20, now().drag ?? 0);
    limit.input.min = now().limit?.min ?? 0;
    limit.input.max = now().limit?.max ?? 170;
    limit.value = now().limit?.value ?? 0;
    speed.value = 0;
    limit.input.disabled = !now().limit;
    speed.input.disabled = !now().motor;
    say(now().text);
    settings();
    push();
  }

  function settings() {
    size = isWay() ? limit.value / 100 : (limit.value * Math.PI) / 180;
    scene.lab.setLimits(joint, ...(now().limits?.(size) ?? [-size, size]));
    if (now().motor) scene.lab.setMotor(joint, speed.value * now().motor.scale, speed.value ? 40 : 0);
  }

  const push = () => now().push(scene.lab, free);

  function draw() {
    view.clear();
    view.floor(1.25, 0.25);
    const flat = scene.lab.place(joint);
    const [place, axis, own] = [0, 3, 6].map((k) => [...flat.subarray(k, k + 3)]);
    const both = scene.lab.jointPoints(joint);
    const points = [[...both.subarray(0, 3)], [...both.subarray(3, 6)]];
    now().draw(view, { place, axis, own, size, points, turn: scene.places()[free].turn });
    scene.draw(view);
    view.flush();
    const reading = scene.lab.reading(joint);
    numbers.set({
      free: now().free,
      reading: now().reading?.(scene.lab, joint) ?? (isWay() || kind.value === "plane" ? centimeters(reading) : degrees(reading)),
      error: gap(scene.lab.largestError()),
      time: `${digits(watch.value, 2)} ms`,
    });
  }

  pullable(view, () => scene);
  restart();
  return {
    redraw: () => draw(),
    frame() {
      watch.run(() => scene.lab.step(FRAME));
      draw();
      view.dirty = false;
    },
  };
}
