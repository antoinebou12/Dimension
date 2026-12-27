// A block of water that falls and flows, made of particles in 2D.

import { View, colors, mix } from "../view.js";
import { Stopwatch, controls, digits, readouts, stage } from "../ui.js";

const [WIDTH, HEIGHT, SPACING] = [3.6, 1.8, 0.03];
const FRAME = 1 / 60;
const SHADES = 24;

export function mount(root, { ParticleLab }) {
  const canvas = stage(root, "Water made of particles in a tank. Stir it with the pointer.");
  canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
  canvas.style.height = "auto";
  const bar = controls(root);
  const show = bar.select("Colors", [["speed", "Speed"], ["density", "Density"]], "speed", () => (view.dirty = true));
  const rounds = bar.slider("Rounds in each small step", { min: 1, max: 10, value: 3 }, () => settings());
  const spread = bar.slider("Push against clumps", { min: 0, max: 0.05, step: 0.005, value: 0.02, format: (v) => digits(v) }, () => settings());
  const cohesion = bar.slider("Cohesion", { min: 0, max: 1, step: 0.05, value: 0.1, format: (v) => digits(v) }, () => settings());
  const viscosity = bar.slider("Viscosity", { min: 0, max: 0.5, step: 0.01, value: 0.02, format: (v) => digits(v) }, () => settings());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { count: "Particles", pairs: "Pairs of neighbors", error: "Squeezed by", time: "Computing time for a picture", rate: "Particles per second" });
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2, HEIGHT / 2] });
  const watch = new Stopwatch();
  let lab = null;
  let pointer = null;

  function settings() {
    lab.setSteps(2, rounds.value);
    lab.setOptions(spread.value, cohesion.value, viscosity.value);
  }

  function restart() {
    lab?.free();
    lab = new ParticleLab(WIDTH, HEIGHT, SPACING);
    lab.fill(0, 0, 1.5, 1.62);
    watch.value = 0;
    settings();
    numbers.set({ count: (lab.positions().length / 2).toLocaleString("en-US") });
  }

  canvas.addEventListener("pointerdown", (e) => {
    const at = view.unproject(e);
    pointer = { at, last: at };
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => pointer && (pointer.at = view.unproject(e)));
  const letGo = () => (pointer = null);
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    const positions = lab.positions();
    const speed = show.value === "speed";
    const values = speed ? lab.velocities() : lab.densities();
    view.clear();
    const { context: c } = view;
    const [left, floor, , k] = view.project([0, 0, 0]);
    const paths = Array.from({ length: SHADES }, () => new Path2D());
    const size = 0.95 * SPACING * k;
    for (let i = 0; i < positions.length / 2; i++) {
      // From standing still to 4 m/s, or from no water to twice the density of water.
      const t = speed ? Math.hypot(values[2 * i], values[2 * i + 1]) / 4 : values[i] / 2;
      const shade = Math.max(0, Math.min(SHADES - 1, Math.floor(t * SHADES)));
      const [x, y] = [left + positions[2 * i] * k, floor - positions[2 * i + 1] * k];
      paths[shade].moveTo(x + size / 2, y);
      paths[shade].arc(x, y, size / 2, 0, 7);
    }
    paths.forEach((path, i) => {
      const t = i / (SHADES - 1);
      const dense = t < 0.5 ? mix(colors.low, colors.shape, 2 * t) : mix(colors.shape, colors.high, 2 * t - 1);
      c.fillStyle = speed ? mix(colors.s1, colors.stage, 0.8 * t) : dense;
      c.fill(path);
    });
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      if (pointer) {
        const speed = [0, 1].map((k) => Math.max(-5, Math.min(5, (pointer.at[k] - pointer.last[k]) / FRAME)));
        lab.stir(pointer.at[0], pointer.at[1], 0.2, ...speed);
        pointer.last = pointer.at;
      }
      watch.run(() => lab.step(FRAME));
      draw();
      const densities = lab.densities();
      // A particle at the surface has fewer neighbors, so only too much water counts.
      const error = densities.reduce((sum, d) => sum + Math.max(0, d - 1), 0) / densities.length;
      numbers.set({
        pairs: lab.pairs().toLocaleString("en-US"),
        error: `${(100 * error).toFixed(1)} %`,
        time: `${digits(watch.value, 2)} ms`,
        rate: `${digits(densities.length / watch.value / 1000, 2)} million`,
      });
      view.dirty = false;
    },
  };
}
