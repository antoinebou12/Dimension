// Joints that pass a motion on: gears, a rack, a rope over wheels, and a rail.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { pullable } from "../joint-scene.js";
import { WorldScene, clock, weld } from "../world-scene.js";
import { circle, diskShape, gearOutline } from "../shapes.js";
import { add, axisAngle, multiply, rotate } from "../math.js";

const DT = 1 / 60;
/** Lets a cylinder lie along z. */
const LYING = axisAngle([1, 0, 0], Math.PI / 2);
/** Brings a mesh around the z axis onto the y axis of a cylinder that lies. */
const BACK = axisAngle([1, 0, 0], -Math.PI / 2);
const TOOTH = 0.05;
const signed = (v, n = 2) => digits(Math.abs(v) < 5e-3 ? 0 : v, n).replace("-", "−");

/** A wheel with teeth on a hinge. One of its teeth points in the direction `first`. */
function wheel(scene, wall, at, radius, teeth, color, first = 0) {
  const body = scene.add("cylinder", [0.06, radius, radius], at, { mass: 2, turn: LYING, color, friction: 0.3 });
  const [sin, cos] = [Math.sin(first), Math.cos(first)];
  const outline = gearOutline(teeth, radius, TOOTH).map(([x, y]) => [cos * x - sin * y, sin * x + cos * y]);
  Object.assign(scene.bodies[body], { mesh: diskShape(outline, 0.06), spin: BACK });
  return { body, joint: scene.lab.connect(body, wall, "hinge", at, [0, 0, 1], []), at, radius };
}

/** A bar with teeth on top: `top` goes from left to right, and `low` is the bottom. */
function comb(top, low, half) {
  const out = [];
  const quad = (a, b, c, d) => out.push(...a, ...b, ...c, ...a, ...c, ...d);
  const wall = ([x, y], [X, Y]) => quad([x, y, half], [X, Y, half], [X, Y, -half], [x, y, -half]);
  for (let i = 0; i + 1 < top.length; i++) {
    const [[x, y], [X, Y]] = [top[i], top[i + 1]];
    quad([x, low, half], [X, low, half], [X, Y, half], [x, y, half]);
    quad([X, low, -half], [x, low, -half], [x, y, -half], [X, Y, -half]);
    wall(top[i], top[i + 1]);
    wall([X, low], [x, low]);
  }
  const [[x, y], [X, Y]] = [top[0], top.at(-1)];
  wall([x, low], [x, y]);
  wall([X, Y], [X, low]);
  return weld(out);
}

const KINDS = {
  gears: {
    name: "Gears", slider: { label: "Speed of the motor", min: -6, max: 6, step: 0.5, value: 3, unit: "rad/s" },
    text: "The small wheel has 12 teeth and the large one 30. For each tooth that goes past on one side, one goes past on the other. So the large wheel is 2.5 times slower, and its torque is 2.5 times larger.",
    build(scene, wall) {
      const small = wheel(scene, wall, [-0.62, 1.1, 0], 0.24, 12, "s2");
      const large = wheel(scene, wall, [0.22, 1.1, 0], 0.6, 30, "s1", Math.PI / 30);
      const next = wheel(scene, wall, [0.22 + 0.6 + 0.3, 1.1, 0], 0.3, 15, "s3", Math.PI);
      // Teeth of one wheel have to meet gaps of the next.
      const axes = [0, 0, 1, 0, 0, 1];
      scene.lab.addGear(small.body, large.body, axes, 12 / 30);
      scene.lab.addGear(large.body, next.body, axes, 30 / 15);
      return { motor: small.joint, marks: [small, large, next], out: [["Large wheel", large.joint, "rad/s"], ["Green wheel", next.joint, "rad/s"]] };
    },
  },
  rack: {
    name: "Rack", slider: { label: "Speed of the motor", min: -4, max: 4, step: 0.5, value: 2, unit: "rad/s" },
    text: "A rack is a gear that was rolled out flat. It turns a turn into a straight way: one radian moves it by one radius. The steering of a car works like this. At the end of the way, the stop is stronger than the motor.",
    build(scene, wall) {
      const pinion = wheel(scene, wall, [0, 1.3, 0], 0.3, 15, "s2", -Math.PI / 2);
      const pitch = (2 * Math.PI * 0.3) / 15;
      const [count, y] = [26, 1.0];
      const profile = [[0, -1], [0.18, -1], [0.32, 1], [0.6, 1], [0.74, -1]];
      const top = Array.from({ length: count }, (_, i) => i).flatMap((i) => profile.map(([part, side]) => [(i + part + 0.04 - count / 2) * pitch, 0.5 * TOOTH * side]));
      const half = (count * pitch) / 2;
      const bar = scene.add("box", [half, 0.06, 0.06], [0, y - 0.06, 0], { mass: 3, color: "s1" });
      scene.bodies[bar].mesh = comb(top.map(([x, z]) => [x, z + 0.06]), -0.06, 0.06);
      const slider = scene.lab.connect(bar, wall, "slider", [0, y - 0.06, 0], [1, 0, 0], [-0.8, 0.8]);
      scene.lab.addRack(pinion.body, bar, [0, 0, 1], [1, 0, 0], 0.3);
      return { motor: pinion.joint, marks: [pinion], out: [["Rack", slider, "m/s"]], back: [slider, 0.78] };
    },
  },
  pulley: {
    name: "Rope", slider: { label: "Orange weight", min: 1, max: 6, step: 0.25, value: 2.25, unit: "kg" },
    text: "The rope on the blue side is doubled. So the blue box only goes up by half of the way that the orange box goes down, and half of its weight is enough to hold it: 2 kg against 4 kg. Pull one of them.",
    build(scene, wall, value) {
      const [over, on] = [[-0.45, 2, 0, 0.45, 2, 0], [-0.45, 1.2, 0, 0.45, 1.2, 0]];
      const light = scene.add("box", [0.13, 0.13, 0.13], [-0.45, 1.07, 0], { mass: value, color: "s2" });
      const heavy = scene.add("box", [0.18, 0.18, 0.18], [0.45, 1.02, 0], { mass: 4, color: "s1" });
      const rails = [light, heavy].map((body, i) => scene.lab.connect(body, wall, "slider", [i ? 0.45 : -0.45, 1.05, 0], [0, 1, 0], [-0.75, 0.6]));
      scene.lab.addPulley(light, heavy, on, over, 2);
      return { ropes: { light, heavy }, out: [["Orange", rails[0], "m/s"], ["Blue", rails[1], "m/s"]] };
    },
  },
  rail: {
    name: "Rail", slider: { label: "Wanted speed", min: -4, max: 4, step: 0.5, value: 2.5, unit: "m/s" },
    text: "The way of this joint is not a line but a smooth curve. The cart may only move along it, and it turns with it. The rail takes all other forces, so the cart cannot fall off, and the motor pushes it uphill.",
    points: [-1.3, 0.7, 0.5, -0.5, 1.5, 0.95, 0.5, 0.6, 0.75, 1.35, 1.15, 0.1, 0.9, 1.85, -0.8, -0.2, 1.05, -0.95, -1.2, 0.75, -0.55],
    build(scene, wall) {
      const { points } = this;
      const cart = scene.add("box", [0.2, 0.09, 0.13], points.slice(0, 3), { mass: 5, color: "s2" });
      const joint = scene.lab.addRail(cart, wall, points, true);
      return { motor: joint, strong: 150, rail: points, out: [["Cart", joint, "m/s"]] };
    },
  },
};

/** Two rails and sleepers along a curve, as loose triangles. */
function track(flat) {
  const out = [];
  const places = Array.from({ length: flat.length / 7 }, (_, i) => ({ at: [...flat.subarray(7 * i, 7 * i + 3)], turn: [...flat.subarray(7 * i + 3, 7 * i + 7)] }));
  const quad = (a, b, c, d) => out.push(...a, ...b, ...c, ...a, ...c, ...d);
  const bar = (p, q, corners) => {
    const [one, two] = [p, q].map(({ at, turn }) => corners.map((c) => add(at, rotate(turn, c))));
    corners.forEach((_, i) => {
      const j = (i + 1) % corners.length;
      quad(one[i], one[j], two[j], two[i]);
    });
  };
  const box = (y, z, r) => [[0, y - r, z - r], [0, y - r, z + r], [0, y + r, z + r], [0, y + r, z - r]];
  for (let i = 0; i + 1 < places.length; i++) {
    for (const side of [-0.1, 0.1]) bar(places[i], places[i + 1], box(-0.13, side, 0.014));
    if (i % 5) continue;
    const { at, turn } = places[i];
    const across = multiply(turn, axisAngle([0, 1, 0], -Math.PI / 2));
    const end = (z) => ({ at: add(at, rotate(turn, [0, -0.155, z])), turn: across });
    bar(end(-0.15), end(0.15), [[0, -0.012, -0.025], [0, -0.012, 0.025], [0, 0.012, 0.025], [0, 0.012, -0.025]]);
  }
  return weld(out);
}

export function mount(root, { WorldLab, railPlaces }) {
  const kind = choice(root, "Machine", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "gears", () => pick());
  const canvas = stage(root, "A small machine. Pull its parts with the pointer.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { motor: "Motor", first: "–", second: "–", load: "Load of the motor" });
  const labels = [...root.querySelectorAll(".readouts dt")];
  const bar = controls(root);
  const sliders = Object.fromEntries(Object.entries(KINDS).map(([id, { slider }]) => {
    const { label, unit, ...range } = slider;
    return [id, bar.slider(label, { ...range, format: (v) => `${v} ${unit}`.replace("-", "−") }, () => (id === "pulley" ? pick() : drive()))];
  }));
  const view = new View(canvas, { target: [0.1, 1.15, 0], fit: [2, 1.2], yaw: 0.3, pitch: 0.2 });
  const scene = new WorldScene(view, { low: [-2.6, 0, -2.6], high: [2.6, 2.6, 2.6], tiles: 4, soft: 0.2 });
  const due = clock(DT);
  let machine = {};
  let way = 1;
  let dirty = true;
  pullable(view, () => scene, 150);

  function pick() {
    const id = kind.value;
    scene.load(new WorldLab());
    scene.floor();
    // Everything hangs on a frame that nothing collides with.
    const wall = scene.lab.addBody("box", [0.01, 0.01, 0.01], [0, 0.02, -1.5], [], 0);
    scene.dress(null);
    machine = KINDS[id].build(scene, wall, sliders[id].value);
    way = 1;
    if (machine.rail) machine.track = track(railPlaces(machine.rail, true, 260));
    for (const [name, slider] of Object.entries(sliders)) slider.input.closest(".control").hidden = name !== id;
    labels[0].parentElement.hidden = labels[3].parentElement.hidden = machine.motor === undefined;
    [1, 2].forEach((k) => {
      const out = machine.out[k - 1];
      labels[k].parentElement.hidden = !out;
      if (out) labels[k].textContent = out[0];
    });
    say(KINDS[id].text);
    drive();
  }

  function drive() {
    if (machine.motor === undefined) return;
    scene.lab.setDrive(machine.motor, "speed", way * sliders[kind.value].value, 0, 0, machine.strong ?? 40);
    dirty = true;
  }

  function step() {
    scene.lab.step(DT);
    dirty = true;
    if (!machine.back) return;
    // Turn around at both ends.
    const [joint, end] = machine.back;
    const [x] = scene.lab.jointState(joint);
    const goes = way * sliders[kind.value].value;
    if (Math.abs(x) > end && x * goes > 0) {
      way = -way;
      drive();
    }
  }

  function draw() {
    const { lab } = scene;
    const extra = [];
    view.clear();
    const places = scene.places();
    for (const { body, radius } of machine.marks ?? []) {
      // A spot on the wheel shows how it turns.
      const { at, turn } = places[body];
      view.dot(add(at, rotate(turn, [0.62 * radius, 0.062, 0])), 5, colors.stage, { ring: false, lift: 500 });
      view.dot(at, 4, colors.ink, { ring: false, lift: 501 });
    }
    if (machine.ropes) {
      const { light, heavy } = machine.ropes;
      const roll = scene.shape("roll", () => diskShape(circle(0.09, 28), 0.04));
      const rope = (a, b) => view.line(a, b, colors.ink, 2, { lift: 400 });
      const [a, b] = [places[light].at, places[heavy].at];
      const top = add(b, [0, 0.3, 0]);
      rope(add(a, [0, 0.13, 0]), [-0.45, 2, 0]);
      rope([-0.36, 2.09, 0], [0.36, 2.09, 0]);
      rope([0.45 - 0.09, 2.09, 0], [0.45 - 0.09, top[1], 0]);
      rope([0.45 + 0.09, 2.25, 0], [0.45 + 0.09, top[1], 0]);
      rope(top, add(b, [0, 0.18, 0]));
      extra.push({ mesh: scene.part("box", [0.75, 0.04, 0.12]), at: [0, 2.29, 0], color: colors.shape });
      for (const at of [[-0.36, 2, 0], top]) extra.push({ mesh: roll, at, color: mix(colors.shape, colors.ink, 0.3) });
    }
    if (machine.track) extra.push({ mesh: machine.track, color: mix(colors.shape, colors.ink, 0.25) });
    scene.render({ extra });
    view.flush();
    const values = {};
    machine.out.forEach(([, joint, unit], k) => (values[k ? "second" : "first"] = `${signed(lab.jointState(joint)[6])} ${unit}`));
    if (machine.motor !== undefined) {
      const state = lab.jointState(machine.motor);
      const rail = Boolean(machine.rail);
      values.motor = `${signed(state[6])} ${rail ? "m/s" : "rad/s"}`;
      values.load = `${signed(Math.hypot(...(rail ? state.subarray(7, 10) : state.subarray(12, 13))))} ${rail ? "N" : "N·m"}`;
    }
    numbers.set(values);
  }

  pick();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
