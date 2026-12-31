// A car, a tank or a motorcycle to drive, with the forces of all wheels.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";
import { WorldScene, clock } from "../world-scene.js";
import { keys, pad } from "../keys.js";
import { iconButton } from "../icons.js";
import { solid } from "../solids.js";
import { boxShape, circle, diskShape } from "../shapes.js";
import { add, axisAngle, rotate, scale, sub } from "../math.js";

const DT = 1 / 60;
/** Numbers for each wheel of `wheels`. */
const WHEEL = 22;
const KINDS = {
  car: { name: "Car", color: "s1", fit: [4.8, 2.7], speed: 9, text: "The car has four wheels. The front ones steer and the rear ones drive. In a fast curve, its weight goes to the outer wheels, and their ovals grow." },
  tank: { name: "Tank", color: "s3", fit: [5.6, 3.1], speed: 6, text: "A tank has no steering wheel. One track runs faster than the other, and the tank turns to the slow side. To do that, all wheels have to slide sideways." },
  motorcycle: { name: "Motorcycle", color: "s2", fit: [3.6, 2], speed: 9, text: "A motorcycle leans into the curve, until its weight and the push to the outside meet in the line between the tires. A rider does the same without thinking." },
};
/** A round trip over a ramp and some bumps, until someone else drives. */
const TOUR = [[0, 12], [6, 26], [20, 32], [32, 24], [32, 6], [24, -8], [10, -14], [0, -8]];

/** A wheel whose axle is the x axis. */
function tire(radius, width) {
  const { points, triangles } = diskShape(circle(radius, 36), width / 2);
  return solid(points.map(([x, y, z]) => [z, y, -x]), triangles);
}

export function mount(root, { WorldLab }) {
  const kind = choice(root, "Vehicle", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "car", () => load());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A vehicle on a plain with a ramp, bumps and cones. Drive with the arrow keys, or W, A, S and D, and brake with the space bar.", "tall");
  const held = keys(canvas);
  pad(canvas, held, {
    up: ["arrow-up", "Gas"], left: ["arrow-left", "Left"], down: ["arrow-down", "Back"], right: ["arrow-right", "Right"], space: ["brake", "Hand brake"],
  });
  const tires = stage(right, "The grip of each tire from above, and how much of it is in use.", "low");
  const numbers = readouts(right, { speed: "Speed", gear: "Gear", engine: "Engine", pull: "Sideways" });
  const say = caption(root);
  const bar = controls(root);
  const grip = bar.slider("Road", { min: 0.1, max: 1, step: 0.05, value: 1, format: (v) => (v > 0.75 ? "dry" : v > 0.45 ? "wet" : v > 0.2 ? "snow" : "ice") }, () => tune());
  const sag = bar.slider("Soft springs", { min: 0.1, max: 0.8, step: 0.05, value: 0.4, format: (v) => `${Math.round(100 * v)} %` }, () => tune());
  const damping = bar.slider("Damping", { min: 0, max: 1.2, step: 0.1, value: 0.7, format: (v) => String(v) }, () => tune());
  const forces = bar.toggle("Forces", true, () => (dirty = true));
  iconButton(bar, "again", "Start again", () => load());
  const view = new View(canvas, { target: [0, 0.8, 0], fit: KINDS.car.fit, yaw: Math.PI + 0.5, pitch: 0.3 });
  const map = new View(tires, { flat: true, target: [0, 0, 0], fit: [1.6, 1.15] });
  const scene = new WorldScene(view, { low: [-24, 0, -24], high: [24, 6, 24], tiles: 1, soft: 0.25 });
  const due = clock(DT);
  let body = 0;
  let goal = 0;
  let dash = [0, 1, 0, 1];
  let wheels = [];
  let place = { at: [0, 1, 0], turn: [1, 0, 0, 0] };
  let ahead = [0, 0, 1];
  let sideways = 0;
  let dirty = true;

  function load() {
    scene.load(new WorldLab());
    scene.floor();
    const ramp = (x, z, angle, long) => scene.add("box", [2.2, 0.1, long], [x, Math.sin(angle) * long - 0.1, z], { turn: axisAngle([1, 0, 0], -angle), friction: 0.8 });
    ramp(1.2, 14, 0.17, 3);
    for (let i = 0; i < 6; i++) scene.add("cylinder", [2.2, 0.09, 0.09], [32, 0, 20 - 1.4 * i], { turn: axisAngle([0, 0, 1], Math.PI / 2), friction: 0.8 });
    for (let i = 0; i < 7; i++) scene.add("cylinder", [0.3, 0.17, 0.05], [22 - 3.2 * i, 0.3, -7 - 1.3 * i + 0.22 * i * i], { mass: 2, color: "s2" });
    for (const [x, y] of [[-0.45, 0.4], [0.45, 0.4], [0, 1.2]]) scene.add("box", [0.4, 0.4, 0.4], [15 + x, y, 33], { mass: 12, color: "shape" });
    body = scene.lab.addVehicle(kind.value, [0, 1.1, -4]);
    scene.dress(KINDS[kind.value].color, 1000);
    [goal, ahead, sideways] = [0, [0, 0, 1], 0];
    view.fit = KINDS[kind.value].fit;
    view.yaw = Math.PI + 0.5;
    view.resize();
    held.release();
    tune();
    say(KINDS[kind.value].text);
  }

  function tune() {
    scene.lab.tuneVehicle(0, sag.value, damping.value, grip.value);
    dirty = true;
  }

  /** Gas, steering and hand brake: from the keys, or along the tour. */
  function wish() {
    if (held.used) return [held.side("down", "up"), held.side("left", "right"), Number(held.held("space"))];
    const [x, z] = TOUR[goal];
    const way = [x - place.at[0], z - place.at[2]];
    if (Math.hypot(...way) < 5) goal = (goal + 1) % TOUR.length;
    // To the right is where x gets smaller when it looks along z.
    const turn = Math.atan2(way[0], way[1]) - Math.atan2(ahead[0], ahead[2]);
    const steer = -Math.atan2(Math.sin(turn), Math.cos(turn)) * 1.6;
    return [dash[0] < KINDS[kind.value].speed * (1 - 0.4 * Math.min(1, Math.abs(steer))) ? 0.7 : 0, Math.max(-0.6, Math.min(0.6, steer)), 0];
  }

  function step() {
    const { lab } = scene;
    const [gas, steer, brake] = wish();
    lab.drive(0, gas, steer, 0, brake, DT);
    lab.step(DT);
    dash = lab.dashboard(0);
    const flat = lab.wheels(0);
    wheels = Array.from({ length: flat.length / WHEEL }, (_, i) => flat.subarray(WHEEL * i, WHEEL * (i + 1)));
    const speeds = lab.speeds(body);
    sideways += 0.1 * (Math.abs(speeds[4] * dash[0]) / 9.81 - sideways);
    place = scene.places()[body];
    const [w, x, y, z] = place.turn;
    ahead = [2 * (x * z + w * y), 0, 1 - 2 * (x * x + y * y)];
    if (place.at[1] < -3) load();
    dirty = true;
  }

  /** The camera follows, and slowly turns behind the vehicle. */
  function follow(dt) {
    const behind = Math.atan2(ahead[0], ahead[2]) + Math.PI + 0.45;
    const turn = behind - view.yaw;
    if (Math.abs(dash[0]) > 1) view.yaw += Math.min(1, 1.2 * dt) * Math.atan2(Math.sin(turn), Math.cos(turn));
    view.target = add(view.target, scale(sub(add(place.at, [0, 0.3, 0]), view.target), Math.min(1, 8 * dt)));
    // The light and the floor come along in whole tiles.
    const [x, z] = [Math.round(view.target[0]), Math.round(view.target[2])];
    scene.low = [x - 24, 0, z - 24];
  }

  function draw() {
    const extra = [];
    const dark = mix(colors.ink, colors.shape, 0.25);
    const share = 0.9 / meanLoad();
    view.clear();
    for (const w of wheels) {
      const [at, turn] = [[...w.subarray(0, 3)], [...w.subarray(3, 7)]];
      const [radius, width] = [w[7], w[8]];
      extra.push({ mesh: scene.shape(`tire ${radius}`, () => tire(radius, width)), at, turn, color: dark });
      extra.push({ mesh: scene.shape(`rim ${radius}`, () => boxShape([width / 2 + 0.012, 0.62 * radius, 0.05])), at, turn, color: colors.shape });
      if (!forces.checked || !w[9]) continue;
      const point = [...w.subarray(10, 13)];
      view.arrow(point, [0, share * w[13], 0], colors.s3, 3, 900);
      view.arrow(point, scale([...w.subarray(14, 17)], share), colors.s2, 3, 901);
    }
    scene.render({ extra });
    view.flush();
    drawTires();
    numbers.set({
      speed: `${Math.round(Math.abs(3.6 * dash[0]))} km/h`, gear: dash[1] < 0 ? "R" : String(dash[1]), engine: `${Math.round(dash[2] / 100) * 100} rpm`,
      pull: `${sideways.toFixed(2)} g`,
    });
  }

  /** What each wheel would carry if all carried the same. */
  const meanLoad = () => Math.max(1, wheels.reduce((sum, w) => sum + w[13], 0) / wheels.length);

  /** From above, with the front on top: an oval for the grip of each tire, and the force in it. */
  function drawTires() {
    map.clear();
    const [q, x, y, z] = place.turn;
    const local = wheels.map((w) => rotate([q, -x, -y, -z], sub([...w.subarray(0, 3)], place.at)));
    const reach = Math.max(0.5, ...local.map((p) => Math.abs(p[2])));
    const wide = Math.max(0.01, ...local.map((p) => Math.abs(p[0])));
    const many = wheels.length > 4;
    const size = (many ? 0.085 : 0.24) / meanLoad();
    wheels.forEach((w, i) => {
      const middle = [(-local[i][0] / wide) * (many ? 0.5 : wide < 0.1 ? 0 : 0.72), (local[i][2] / reach) * (many ? 0.92 : 0.58), 0];
      const [push, side, a, b] = [w[17], w[18], w[20], w[19]].map((v) => size * v);
      const ring = Array.from({ length: 40 }, (_, k) => add(middle, [a * Math.cos((Math.PI * k) / 20), b * Math.sin((Math.PI * k) / 20), 0]));
      const slides = w[21] > 0.98;
      const color = slides ? colors.bad : colors.s1;
      map.polygon(ring, { fill: fade(color, 0.16), stroke: color, width: 1.8 });
      map.arrow(middle, [-side, push, 0], colors.s2, many ? 2 : 3, 2);
    });
    map.flush();
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      follow(dt);
      if (dirty || view.dirty || map.dirty) draw();
      dirty = view.dirty = map.dirty = false;
    },
  };
}
