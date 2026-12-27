// Position based fluids: a breaking dam, the density of each particle, and its neighbors.

import { View, WorldPainter, colors, fade, sequential, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { Stopwatch, caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { length, sub } from "../math.js";

const SPACING = 0.1;
const POOL = [1.75, 1, 0.42];
// Cut open, the view leaves out what is in front of this depth.
const CUT = 0.06;

export function mount(root, { PhysicsWorld, fluidKernel, fluidNeighbors }) {
  const canvas = stage(root, "Water in a narrow tank. Click a particle to see its neighbors.", "tall");
  const view = new View(canvas, { fit: [2.05, 1.12], target: [0, 0.85, 0], yaw: 0.22, pitch: 0.16 });
  legend(root, [["seq-0", "Loose, at the surface"], ["seq-1", "Dense"], ["s2", "Picked particle and its neighbors"], ["s3", "Crates and jelly"]]);
  const say = caption(root);
  const bar = controls(root);
  const color = bar.select("Color", [["density", "Density"], ["speed", "Speed"]], "density");
  const iterations = bar.slider("Density iterations", { min: 1, max: 8, value: 2 }, (v) => (world.iterations = v));
  const crates = bar.toggle("Crates and jelly", true, () => rebuild());
  const cut = bar.toggle("Cut open", true);
  const paused = bar.toggle("Pause", false);
  bar.button("Let the dam break again", () => rebuild());
  const numbers = readouts(root, { count: "Particles", average: "Average density", worst: "Largest compression", neighbors: "Neighbors of the picked one", time: "Time per step" });
  const charts = h("div", { class: "pair" });
  root.append(charts);
  const [cellA, cellB] = [charts.appendChild(h("div")), charts.appendChild(h("div"))];
  const kernelChart = lineChart(cellA, { title: "The kernel: how much a neighbor counts", x: "Distance (m)", y: "Share of the density" });
  const densityChart = lineChart(cellB, { title: "Average density inside the water", x: "Seconds", y: "Rest density = 1" });
  let world = null;
  let painter = null;
  let picked = 0;
  let last = null;
  let time = 0;
  let history = [];
  const watch = new Stopwatch();

  function rebuild() {
    world?.free();
    world = new PhysicsWorld();
    world.addContainer([0, POOL[1], 0], POOL);
    world.addFluidBox([-1.05, 0.72, 0], [13, 14, 8], SPACING, 1000);
    if (crates.checked) {
      world.addBox([0.4, 0.2, 0], [0.18, 0.18, 0.18], 14);
      world.addBox([0.95, 0.15, 0.05], [0.14, 0.14, 0.2], 60);
      world.addSoftBox([1.35, 0.45, 0], [2, 2, 2], 0.17, 300, 2e4, 0.35);
    }
    world.iterations = iterations.value;
    painter = new WorldPainter(world, { fluids: 1, softBodies: crates.checked ? 1 : 0, colorOf: (i) => (painter.shapes[4 * i] ? colors.s3 : colors.shape) });
    picked = 13 * 14 * 4 + 13 * 5 + 6;
    last = null;
    time = 0;
    history = [];
    const kernel = fluidKernel(world, 0, 41);
    kernelChart.update({ series: [{ name: "Weight", color: "s1", points: Array.from({ length: 41 }, (_, i) => [Number(kernel[3 * i].toFixed(4)), kernel[3 * i + 1]]) }] });
  }

  canvas.addEventListener("click", (e) => {
    const box = canvas.getBoundingClientRect();
    const [x, y] = [e.clientX - box.left, e.clientY - box.top];
    const flat = world.particles();
    const [start, count] = painter.fluids[0];
    let best = { score: 18 };
    for (let i = 0; i < count; i++) {
      const p = [...flat.subarray(3 * (start + i), 3 * (start + i) + 3)];
      if (cut.checked && p[2] > CUT) continue;
      const [sx, sy, z] = view.project(p);
      const d = Math.hypot(sx - x, sy - y);
      // Among the particles under the pointer, take the one in front.
      if (d < 9 && (best.i == null || z > best.z)) best = { i, z, score: d };
    }
    if (best.i != null) picked = best.i;
  });

  function draw() {
    const density = world.fluidDensities(0);
    const flat = world.particles();
    const [start, count] = painter.fluids[0];
    const at = (i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
    let speeds = null;
    if (color.value === "speed") {
      speeds = Array.from({ length: count }, (_, i) => (last ? length(sub(at(start + i), last(start + i))) * 60 : 0));
      const old = flat;
      if (!paused.checked) last = (i) => [old[3 * i], old[3 * i + 1], old[3 * i + 2]];
    } else {
      last = null;
    }
    const near = fluidNeighbors(world, 0, start + picked);
    const neighbors = new Map();
    for (let i = 0; i < near.length; i += 3) neighbors.set(near[i] - start, near[i + 2]);
    const strongest = Math.max(...neighbors.values());

    view.clear();
    view.wireBox([-POOL[0], 0, -POOL[2]], [POOL[0], 2 * POOL[1] - 0.3, POOL[2]], colors.shape, 1.5, { lift: -50 });
    painter.draw(view, {
      particles: flat,
      fluidColor: () => (i) => {
        if (cut.checked && flat[3 * (start + i) + 2] > CUT) return null;
        const base = speeds ? sequential(speeds[i] / 3) : sequential(0.1 + 1.6 * (density[i] - 0.45));
        return neighbors.has(i) ? base : fade(base, 0.92);
      },
    });
    for (const [i, weight] of neighbors) {
      const p = at(start + i);
      if (i !== picked) view.line(at(start + picked), p, colors.s2, 1.2, { lift: 30 });
      view.dot(p, i === picked ? 8 : 2.5 + 3.5 * (weight / strongest), i === picked ? colors.s2 : mix(colors.s2, colors.stage, 0.25), { lift: 31, ring: i === picked });
    }
    view.flush();

    // Particles at the surface have few neighbors, so only the inside shows how well the rule holds.
    const inner = density.filter((d) => d > 0.85);
    const average = inner.reduce((a, b) => a + b, 0) / (inner.length || 1);
    numbers.set({
      count,
      average: digits(average),
      worst: `${digits(100 * Math.max(0, Math.max(...density) - 1), 2)} %`,
      neighbors: neighbors.size - 1,
      time: `${digits(watch.value, 2)} ms`,
    });
    say(`The picked particle has ${neighbors.size - 1} neighbors and a density of ${digits(density[picked])}. ${density[picked] < 0.85 ? "It is near the surface, where neighbors are missing. That is allowed, because water only resists being squeezed." : "Close neighbors count more, which the size of the dots shows."}`);
    return average;
  }

  rebuild();
  let owed = 0;
  return {
    frame(dt) {
      if (!paused.checked) {
        owed = Math.min(owed + dt, 2 / 60);
        while (owed >= 1 / 60) {
          owed -= 1 / 60;
          time += 1 / 60;
          watch.run(() => world.step(1 / 60));
        }
      }
      const average = draw();
      if (time <= 10 && time - (history.at(-1)?.[0] ?? -1) >= 0.1) {
        history.push([Number(time.toFixed(2)), average]);
        densityChart.update({ series: [{ name: "Density", color: "s1", points: [...history] }] });
      }
    },
  };
}
