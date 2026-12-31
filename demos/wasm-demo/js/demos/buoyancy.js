// A floating body with the pressure of the water on each wet piece of its skin.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { WorldScene, clock } from "../world-scene.js";
import { pullable } from "../joint-scene.js";
import { iconButton } from "../icons.js";
import { solid } from "../solids.js";
import { add, axisAngle, cross, dot, scale } from "../math.js";

const DT = 1 / 60;
const LEVEL = 1.6;
const G = 9.81;
const SIDE = 26;
const REACH = 2;
const HULL = [[-0.38, 0.3, -1], [0.38, 0.3, -1], [-0.24, -0.3, -0.85], [0.24, -0.3, -0.85], [-0.42, 0.3, 0.3], [0.42, 0.3, 0.3], [-0.24, -0.3, 0.45], [0.24, -0.3, 0.45], [0, 0.34, 1.15], [0, -0.22, 0.75]];
const SHAPES = {
  crate: { name: "Crate", kind: "box", size: [0.45, 0.45, 0.45], turn: axisAngle([0.3, 0.2, 1], 0.7) },
  raft: { name: "Raft", kind: "box", size: [0.8, 0.13, 0.6], turn: axisAngle([1, 0, 0.4], 0.5) },
  log: { name: "Log", kind: "cylinder", size: [0.8, 0.27, 0.27], turn: axisAngle([1, 0, 0.2], 0.6) },
  ball: { name: "Ball", kind: "ball", size: [0.5], turn: [1, 0, 0, 0] },
  ship: { name: "Ship", kind: "hull", size: HULL.flat(), turn: axisAngle([0, 0, 1], 0.5) },
};
const LIQUIDS = { 1000: "Fresh water", 1240: "Dead Sea", 790: "Alcohol" };

export function mount(root, { WorldLab }) {
  const shape = choice(root, "Body", Object.entries(SHAPES).map(([id, { name }]) => [id, name]), "crate", () => load());
  const canvas = stage(root, "A body that floats in water. The arrows are the pressure of the water on its skin. Pull the body with the pointer.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { below: "Below the water", share: "Density of body / water", push: "Push of the water", weight: "Weight" });
  const bar = controls(root);
  const density = bar.slider("Density of the body", { min: 50, max: 1500, step: 50, value: 500, format: (v) => `${v} kg/m³` }, () => load(true));
  const liquid = bar.select("Liquid", Object.entries(LIQUIDS), "1000", () => fill());
  const waves = bar.slider("Waves", { min: 0, max: 25, step: 1, value: 0, format: (v) => (v ? `${2 * v} cm` : "none") }, () => fill());
  const arrows = bar.toggle("Pressure", true, () => (dirty = true));
  iconButton(bar, "drop", "Drop it again", () => load());
  const view = new View(canvas, { target: [0, 1.15, 0], fit: [3.1, 1.75], yaw: 0.5, pitch: 0.2 });
  const scene = new WorldScene(view, { low: [-3.4, 0, -3.4], high: [3.4, 3.4, 3.4], tiles: 2, soft: 0.2 });
  const due = clock(DT);
  let body = 0;
  let volume = 1;
  let push = 0;
  let calm = 0;
  let dirty = true;
  pullable(view, () => scene, 6000);

  /** Volume between the skin and the middle. */
  function volumeOf(kind, size) {
    const lab = new WorldLab();
    const skin = lab.skin(lab.addBody(kind, size, [0, 0, 0], [], 1));
    lab.free();
    let sum = 0;
    for (let i = 0; i < skin.length; i += 9) {
      const [a, b, c] = [0, 3, 6].map((k) => [...skin.subarray(i + k, i + k + 3)]);
      sum += dot(a, cross(b, c)) / 6;
    }
    return sum;
  }

  function load(stay = false) {
    const { kind, size, turn } = SHAPES[shape.value];
    const old = stay ? scene.places()[body] : null;
    volume = volumeOf(kind, size);
    scene.load(new WorldLab());
    scene.floor();
    // Glass around the water, or the waves carry everything away.
    for (const side of [-1, 1]) {
      scene.lab.addBody("box", [0.2, 4, 3], [side * (REACH + 0.2), 3, 0], [], 0);
      scene.lab.addBody("box", [3, 4, 0.2], [0, 3, side * (REACH + 0.2)], [], 0);
    }
    scene.dress(null);
    body = scene.add(kind, size, old?.at ?? [0, LEVEL + 0.9, 0], { mass: density.value * volume, turn: old?.turn ?? turn, color: "s2" });
    fill();
  }

  function fill() {
    scene.lab.setWater(LEVEL, Number(liquid.value), waves.value / 100, 2.6);
    calm = 0;
    const share = density.value / Number(liquid.value);
    say(share > 1.02 ? "The body is heavier than the water that it pushes away, so it sinks to the ground. The pressure still carries a part of its weight."
      : `Below, the water is under more pressure than above. All arrows together push upward. The body rests when ${Math.round(100 * share)} % of it is in the water.`);
    dirty = true;
  }

  function step() {
    scene.lab.step(DT);
    calm += DT;
    dirty = true;
  }

  /** The surface of the water as a grid, and a wall of water below its front. */
  function surface() {
    const spots = [];
    for (let i = 0; i <= SIDE; i++) for (let j = 0; j <= SIDE; j++) spots.push(REACH * ((2 * i) / SIDE - 1), REACH * ((2 * j) / SIDE - 1));
    const heights = scene.lab.waterHeights(spots);
    const points = Array.from(heights, (y, i) => [spots[2 * i], y, spots[2 * i + 1]]);
    const triangles = [];
    const quad = (a, b, c, d) => triangles.push(a, b, c, a, c, d);
    const at = (i, j) => i * (SIDE + 1) + j;
    for (let i = 0; i < SIDE; i++) for (let j = 0; j < SIDE; j++) quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
    // The four sides of the block of water.
    const rim = [];
    for (let k = 0; k < SIDE; k++) rim.push(at(k, 0));
    for (let k = 0; k < SIDE; k++) rim.push(at(SIDE, k));
    for (let k = SIDE; k > 0; k--) rim.push(at(k, SIDE));
    for (let k = SIDE; k > 0; k--) rim.push(at(0, k));
    const first = points.length;
    rim.forEach((v) => points.push([points[v][0], 0.01, points[v][2]]));
    rim.forEach((v, k) => {
      const next = (k + 1) % rim.length;
      quad(v, rim[next], first + next, first + k);
    });
    return solid(points, triangles);
  }

  function draw() {
    const { lab } = scene;
    const flat = lab.pressures(body);
    view.clear();
    let up = 0;
    const size = 0.42 / (Number(liquid.value) * G * 0.55);
    for (let i = 0; i < flat.length; i += 6) {
      const [at, force] = [[...flat.subarray(i, i + 3)], [...flat.subarray(i + 3, i + 6)]];
      up += force[1];
      if (!arrows.checked) continue;
      // As long as the pressure there, not as the force on a piece of any size.
      const depth = Math.max(0, lab.waterHeights([at[0], at[2]])[0] - at[1]);
      const way = scale(force, (Number(liquid.value) * G * depth * size) / (Math.hypot(...force) || 1));
      const front = dot(way, view.fromView([0, 0, 1])) < 0;
      view.arrow(add(at, scale(way, -1)), way, front ? colors.s1 : mix(colors.s1, colors.stage, 0.55), front ? 2.2 : 1.4, front ? 900 : 300);
    }
    push += (up - push) * (calm > 0.2 ? 0.2 : 1);
    const water = surface();
    scene.render({ extra: [{ mesh: water, color: mix(colors.s1, "#ffffff", 0.35), cover: 0.34 }] });
    scene.free(water);
    view.flush();
    const weight = density.value * volume * G;
    numbers.set({
      below: `${Math.round((100 * push) / (Number(liquid.value) * G * volume))} %`, share: `${Math.round((100 * density.value) / Number(liquid.value))} %`,
      push: `${digits(Math.max(0, Math.round(push)), 4)} N`, weight: `${digits(Math.round(weight), 4)} N`,
    });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
