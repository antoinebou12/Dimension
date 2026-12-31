// Five liquids race down a slope: what runs, what creeps, and what stays.

import { drawCloud } from "../particles-3d.js";
import { View, colors, mix, sequential } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";

const SPACING = 0.05;
const LANE = 0.45;
const [LONG, WALL] = [2.6, 0.14];
const BLOCK = [7, 7, 9];
const LIQUIDS = [["water", "Water", 1000, "#3f8fd8"], ["honey", "Honey", 1420, "#e09a1f"], ["ketchup", "Ketchup", 1150, "#c5301c"], ["toothpaste", "Toothpaste", 1300, "#35b5a5"], ["starch", "Starch", 1250, "#b9a98a"]];
const START = -LONG / 2 + (BLOCK[2] * SPACING) / 2 + 0.03;

export function mount(root, { PhysicsWorld }) {
  const paint = choice(root, "Color", [["liquid", "Which liquid"], ["thickness", "How thick it feels"]], "liquid", () => {});
  const canvas = stage(root, "Five lanes on a slope, with a different liquid in each of them.", "tall");
  const view = new View(canvas, { fit: [2.5, 1.7], target: [0, 0.02, 0.1], yaw: 0.35, pitch: 0.62 });
  const say = caption(root);
  const numbers = readouts(root, Object.fromEntries([...LIQUIDS.map(([id, name]) => [id, name]), ["time", "Time per step"]]));
  const bar = controls(root);
  const tilt = bar.slider("Slope", { min: 0, max: 45, value: 24, format: (v) => `${v}°` }, lean);
  const paused = bar.toggle("Pause", false);
  bar.button("Start again", rebuild);
  const watch = new Stopwatch();
  const x = (lane) => (lane - (LIQUIDS.length - 1) / 2) * LANE;
  const half = (LIQUIDS.length * LANE) / 2;
  let world = null;
  let turned = new Float32Array(0);

  function rebuild() {
    world?.free();
    world = new PhysicsWorld();
    world.addContainer([0, 1, 0], [half, 1, LONG / 2]);
    for (let k = 1; k < LIQUIDS.length; k++) world.addBox([x(k) - LANE / 2, WALL / 2, 0], [0.012, 1, LONG / 2], 0);
    LIQUIDS.forEach(([name, , density], k) => {
      const fluid = world.addFluidBox([x(k), (BLOCK[1] * SPACING) / 2, START], BLOCK, SPACING, density);
      world.fillFluid(fluid, name);
    });
    lean();
  }

  /** The slope stays level for the engine, and gravity leans instead. */
  function lean() {
    const angle = (tilt.value * Math.PI) / 180;
    world.setGravity([0, -9.81 * Math.cos(angle), 9.81 * Math.sin(angle)]);
    say(tilt.value < 6
      ? "On flat ground, honey still spreads, only slowly. Toothpaste keeps its shape, because its own weight is not enough to pass its limit."
      : "Water is down at once. Ketchup gets thinner where it slides, so it gets ahead of honey. Toothpaste moves as one piece until its layer is too thin to pass the limit.");
  }

  function place([px, py, pz]) {
    const angle = (tilt.value * Math.PI) / 180;
    const [s, c] = [Math.sin(angle), Math.cos(angle)];
    return [px, py * c - pz * s, py * s + pz * c];
  }

  function draw() {
    const flat = world.particles();
    if (turned.length !== flat.length) turned = new Float32Array(flat.length);
    for (let i = 0; i < flat.length; i += 3) turned.set(place([flat[i], flat[i + 1], flat[i + 2]]), i);
    view.clear();
    const board = (points, fill) => view.polygon(points.map(place), { fill, stroke: colors.line });
    board([[-half, 0, -LONG / 2], [half, 0, -LONG / 2], [half, 0, LONG / 2], [-half, 0, LONG / 2]], mix(colors.stage, colors.ink, 0.07));
    for (let k = 0; k <= LIQUIDS.length; k++) {
      const wall = x(k) - LANE / 2;
      board([[wall, 0, -LONG / 2], [wall, 0, LONG / 2], [wall, WALL, LONG / 2], [wall, WALL, -LONG / 2]], mix(colors.stage, colors.ink, 0.2));
    }
    view.flush();
    const count = BLOCK[0] * BLOCK[1] * BLOCK[2];
    const thick = paint.value === "thickness" ? LIQUIDS.flatMap((_, k) => [...world.fluidThickness(k)]) : null;
    // From 0.001 Pa s, like water, to 10000 Pa s.
    const shade = (i) => sequential((Math.log10(Math.max(1e-3, thick[i])) + 3) / 7);
    drawCloud(view, turned, 0.62 * SPACING, thick ? shade : (i) => LIQUIDS[Math.floor(i / count)][3]);
    const ways = {};
    LIQUIDS.forEach(([id, name], k) => {
      let front = -Infinity;
      for (let i = k * count; i < (k + 1) * count; i++) front = Math.max(front, flat[3 * i + 2]);
      ways[id] = `${Math.round(100 * (front + LONG / 2))} cm`;
      view.text(place([x(k), WALL + 0.02, -LONG / 2]), name, { align: "center", dx: 0, dy: -6 });
    });
    view.flush();
    numbers.set({ ...ways, time: `${digits(watch.value, 2)} ms` });
  }

  rebuild();
  return {
    frame() {
      if (!paused.checked) watch.run(() => world.step(1 / 60));
      draw();
    },
    redraw: draw,
  };
}
