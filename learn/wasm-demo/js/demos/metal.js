// A press crushes a tube. Metal keeps its folds, and rubber takes its old shape back.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";
import { circle, diskShape } from "../shapes.js";
import { axisAngle } from "../math.js";

const [RADIUS, HEIGHT, AROUND, ROWS] = [0.025, 0.08, 28, 16];
/** Milliseconds of computing for each picture. The press waits for the computer. */
const BUDGET = 9;
/** Young's modulus, Poisson's ratio, density, yield stress and hardening. */
const KINDS = {
  aluminium: { name: "Aluminium", numbers: [70e9, 0.33, 2700, 150e6, 200e6], color: "shape" },
  hard: { name: "Aluminium that hardens more", numbers: [70e9, 0.33, 2700, 150e6, 1500e6], color: "shape" },
  rubber: { name: "Rubber", numbers: [2e6, 0.45, 1100, Infinity, 0], color: "s1" },
};
/** The press is this many times slower than sound in the wall, so that the push reaches all of it. */
const SLOWER = 300;
/** This much flow is drawn in the full color. */
const MUCH = 0.6;

export function mount(root, { ShellLab }) {
  const pick = choice(root, "Material", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "aluminium", () => restart());
  const canvas = stage(root, "A standing tube that is crushed by a flat press from above", "tall");
  const view = new View(canvas, { target: [0, 0.046, 0], fit: [0.085, 0.056], yaw: 0.5, pitch: 0.28 });
  const solids = new Solids(view);
  const bar = controls(root);
  const wall = bar.slider("Wall", { min: 0.8, max: 2, step: 0.2, value: 1.2, format: (v) => `${v} mm` }, () => restart());
  const way = bar.slider("Crush it by", { min: 5, max: 65, step: 5, value: 60, format: (v) => `${v} %` }, () => restart());
  bar.button("Crush a new tube", () => restart());
  const numbers = readouts(root, { height: "Height of the tube", force: "Force of the press", work: "Work that went in", back: "Work that came back", flowed: "Largest flow of the metal" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Force of the press", x: "Way of the press in mm", y: "Force", height: 220, format: (v) => force(1000 * v) });
  /** The force of rubber is thousands of times smaller, so it has its own unit. */
  function force(newtons) {
    if (state?.rubber) return `${digits(Math.max(0, newtons) < 0.01 ? 0 : newtons, 2)} N`;
    return `${digits(newtons < 1 ? 0 : newtons / 1000, 3)} kN`;
  }
  const plate = diskShape(circle(0.045, 48), 0.002);
  const flat = axisAngle([1, 0, 0], Math.PI / 2);
  let lab, skin, state;

  function restart() {
    if (skin) solids.free(skin);
    lab?.free();
    const [young, poisson, density, limit, hardening] = KINDS[pick.value].numbers;
    const thick = wall.value / 1000;
    lab = ShellLab.tube(RADIUS, HEIGHT, AROUND, ROWS, [young, poisson, density, thick, limit, hardening]);
    lab.setWorld(0, 0, 0);
    skin = new ClothSkin(lab.triangles(), lab.positions(), { half: thick / 2, rim: true });
    const sound = Math.sqrt(young / density);
    const speed = sound / SLOWER;
    const rubber = pick.value === "rubber";
    lab.setPress(HEIGHT, speed);
    // The mean force on the folds, by Abramowicz and Jones.
    const moment = (limit * thick ** 2) / (2 * Math.sqrt(3));
    const mean = (moment * (20.79 * Math.sqrt((2 * RADIUS) / thick) + 11.9)) / 0.86;
    state = { phase: "down", speed, sound, rubber, mean, way: 0, work: 0, back: 0, force: 0, curve: [], after: [], small: 24 * lab.longestStep() };
    chart.update({ series: [{ name: "Press", color: "s1", points: [[0, 0], [1, 0]] }] });
  }

  const top = (positions) => {
    let most = 0;
    for (let i = 1; i < positions.length; i += 3) most = Math.max(most, positions[i]);
    return most;
  };

  /** One group of small steps. */
  function advance() {
    const { phase, small } = state;
    lab.step(small);
    const [height, force] = lab.press();
    const moved = HEIGHT - height - state.way;
    state.way += moved;
    state[phase === "down" ? "work" : "back"] += force * Math.abs(moved);
    // The points hit the press one after the other, so the force is smoothed over half a millimeter.
    state.force += (force - state.force) * Math.min(1, Math.abs(moved) / 5e-4);
    const curve = phase === "down" ? state.curve : state.after;
    if (state.way >= 0 && (!curve.length || Math.abs(state.way - curve.at(-1)[0] / 1000) > 4e-4)) curve.push([1000 * state.way, state.force / 1000]);
    if (phase === "down" && state.way >= (way.value / 100) * HEIGHT) {
      // The press goes back up. Without a load on the metal, nobody has to wait for it.
      lab.setPress(height, state.rubber ? -state.speed : -3 * state.speed);
      lab.setWorld(0, (0.1 * state.sound) / HEIGHT, 0);
      state.phase = "up";
      state.after.push(state.curve.at(-1));
    }
    if (phase === "up" && state.way <= -0.004) state.phase = "done";
  }

  function draw() {
    view.clear();
    view.floor(0.08, 0.02);
    solids.draw([
      { mesh: skin, color: colors[KINDS[pick.value].color], core: colors.s2 },
      { mesh: plate, place: [0, HEIGHT - state.way + 0.002 + skin.half, 0], turn: flat, color: mix(colors.ink, colors.stage, 0.45) },
    ], { shadows: true });
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      const start = performance.now();
      while (state.phase !== "done" && performance.now() - start < BUDGET) advance();
      const { phase, rubber, curve, after } = state;
      const positions = lab.positions();
      const flowed = lab.flowed();
      skin.move(positions, flowed.map((x) => Math.min(1, x / MUCH)));
      draw();
      const height = top(positions);
      const least = HEIGHT - (curve.at(-1)?.[0] ?? 0) / 1000;
      numbers.set({
        height: `${(1000 * height).toFixed(1)} mm of ${1000 * HEIGHT}`,
        force: force(state.force),
        work: `${digits(state.work, 3)} J`,
        back: phase === "down" ? "–" : `${digits((100 * state.back) / state.work, 2)} %`,
        flowed: rubber ? "nothing flows" : `${(100 * flowed.reduce((a, b) => Math.max(a, b), 0)).toFixed(0)} %`,
      });
      if (curve.length > 1) {
        const series = [{ name: "Down", color: "s1", points: curve }];
        if (after.length > 1) series.push({ name: "Up again", color: "s2", points: after.toReversed() });
        if (!rubber) series.push({ name: "Mean by formula", quiet: true, points: [[0, state.mean / 1000], [curve.at(-1)[0], state.mean / 1000]] });
        chart.update({ series });
      }
      say(phase === "down"
        ? rubber
          ? "Rubber folds as well, but its shape at rest stays the same. All the work waits in the folds."
          : "The wall first resists, until a whole ring yields. From then on, one ring folds after the other, and each new fold needs a new peak of force. Orange metal has flowed."
        : rubber
          ? "The rubber follows the press up and is a tube again. But not all of the work comes back: each fold snaps in and out with a jolt, and the swinging becomes heat."
          : `The press goes up, but the tube only follows for ${(1000 * Math.max(0, height - least)).toFixed(1)} mm. The rest stays, and the work became heat in the folds. That is how the front of a car protects the people inside.`);
    },
  };
}
