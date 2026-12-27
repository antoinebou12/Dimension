// Particles that measure their density with a kernel, and one round of corrections of Position Based Fluids.

import { View, colors, fade, rgb } from "../view.js";
import { Stopwatch, controls, digits, legend, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [WIDTH, HEIGHT, SPACING] = [2.4, 1.2, 0.1];
const PIXELS = 120;
/** The arrows are longer than the way of the particles, so that you can see them. */
const LONGER = 4;

export function mount(root, { ParticleLab }) {
  const canvas = stage(root, "Particles in a box, on top of the density as colors. Drag a particle with the pointer.");
  canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
  canvas.style.height = "auto";
  legend(root, [["high", "Too dense"], ["low", "Too thin"], ["s2", "Chosen particle and its neighbors"], ["ink", `Correction, ${LONGER} times as long`]]);
  const bar = controls(root);
  const kernel = bar.select("Kernel of the colors", [["poly6", "Poly6"], ["spline", "Cubic spline"], ["wendland", "Wendland C2"], ["spiky", "Spiky"]], "poly6", () => (stale = true));
  const arrows = bar.toggle("Show corrections", true, () => (view.dirty = true));
  bar.button("One round of corrections", () => round());
  const always = bar.toggle("Always correct", false);
  bar.button("Mix again", () => restart());
  const numbers = readouts(root, { near: "Neighbors", density: "Density at the chosen one", error: "Average error of the density", rounds: "Rounds", time: "Computing time for a round" });
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2, HEIGHT / 2] });
  const pixels = new Pixels(PIXELS, (PIXELS * HEIGHT) / WIDTH);
  const watch = new Stopwatch();
  let lab = null;
  let chosen = 0;
  let rounds = 0;
  let stale = true;
  let held = null;
  let state = null;

  function restart() {
    lab?.free();
    lab = new ParticleLab(WIDTH, HEIGHT, SPACING);
    lab.fill(0, 0, WIDTH, HEIGHT);
    lab.scatter(0.045, 7);
    const flat = lab.positions();
    // The particle that is the closest to the middle.
    chosen = nearest(flat, WIDTH / 2, HEIGHT / 2)[0];
    rounds = 0;
    stale = true;
  }

  function nearest(flat, x, y) {
    let best = [0, Infinity];
    for (let i = 0; i < flat.length / 2; i++) {
      const distance = Math.hypot(flat[2 * i] - x, flat[2 * i + 1] - y);
      if (distance < best[1]) best = [i, distance];
    }
    return best;
  }

  function round() {
    watch.run(() => lab.correct());
    rounds += 1;
    if (held) lab.moveTo(chosen, ...held);
    stale = true;
  }

  const inBox = ([x, y]) => [Math.max(0.01, Math.min(WIDTH - 0.01, x)), Math.max(0.01, Math.min(HEIGHT - 0.01, y))];
  canvas.addEventListener("pointerdown", (e) => {
    const at = view.unproject(e);
    const [found, distance] = nearest(lab.positions(), at[0], at[1]);
    if (distance > SPACING) return;
    chosen = found;
    held = inBox(at);
    canvas.setPointerCapture(e.pointerId);
    lab.moveTo(chosen, ...held);
    stale = true;
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!held) return;
    held = inBox(view.unproject(e));
    lab.moveTo(chosen, ...held);
    stale = true;
  });
  const letGo = () => (held = null);
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  /** Asks the program for everything that the picture shows. */
  function measure() {
    lab.measure();
    const near = lab.neighbors(kernel.value, chosen);
    state = { positions: lab.positions(), densities: lab.densities(), corrections: lab.corrections(), near };
    const field = lab.densityField(kernel.value, WIDTH, HEIGHT, SPACING, PIXELS);
    const [low, mid, high] = [colors.low, colors.mid, colors.high].map(rgb);
    pixels.paint((i) => {
      const row = pixels.height - 1 - Math.floor(i / PIXELS);
      const t = Math.max(-1, Math.min(1, 1.6 * (field[row * PIXELS + (i % PIXELS)] - 1)));
      const end = t < 0 ? low : high;
      return mid.map((x, k) => x + Math.abs(t) * (end[k] - x));
    });
    const error = state.densities.reduce((sum, d) => sum + Math.abs(d - 1), 0) / state.densities.length;
    numbers.set({
      near: near.length / 3 - 1,
      density: `${digits(state.densities[chosen])} × water`,
      error: `${(100 * error).toFixed(1)} %`,
      rounds,
      time: rounds ? `${digits(watch.value, 2)} ms` : "none yet",
    });
    stale = false;
    view.dirty = true;
  }

  function draw() {
    const { positions, corrections, near } = state;
    const at = (i) => [positions[2 * i], positions[2 * i + 1], 0];
    view.clear();
    pixels.fit(view, { smooth: true });
    const { context: c } = view;
    const [x, y, , k] = view.project(at(chosen));
    c.strokeStyle = colors.s2;
    c.lineWidth = 2;
    c.beginPath();
    c.arc(x, y, lab.radius * k, 0, 7);
    c.stroke();
    // The share of each neighbor in the density, as the width of a line.
    const most = Math.max(...near.filter((_, i) => i % 3 === 2));
    const close = new Map();
    for (let i = 0; i < near.length; i += 3) close.set(near[i], near[i + 2] / most);
    for (const [i, share] of close) if (i !== chosen) view.line(at(chosen), at(i), fade(colors.s2, 0.75), 0.5 + 6 * share, { lift: 1 });
    for (let i = 0; i < positions.length / 2; i++) {
      view.dot(at(i), Math.max(2, 0.018 * k), i === chosen ? colors.s2 : close.has(i) ? colors.s2 : colors.muted, { ring: false, lift: 2 });
      if (arrows.checked) {
        const way = [LONGER * corrections[2 * i], LONGER * corrections[2 * i + 1], 0];
        if (Math.hypot(...way) * k > 3) view.arrow(at(i), way, colors.ink, 1.5, 4);
      }
    }
    view.dot(at(chosen), Math.max(4, 0.032 * k), colors.s2, { lift: 5 });
    view.flush();
  }

  restart();
  return {
    redraw: () => (stale = true),
    frame() {
      if (always.checked) round();
      if (stale) measure();
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
