// The same soft beam on a wall, four times, and what each method computes with.

import { View, colors, fade, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, h, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { vectors2 } from "../methods-scene.js";

const FRAME = 1 / 60;
const HIGH = 0.2;
const [POISSON, DENSITY] = [0.3, 1000];
/** Seconds in the chart, and how many meters it goes down. */
const [LONG, LOWEST] = [2, 1.3];
/** The two methods without a limit still need some small steps to be exact. */
const ENOUGH = { energy: 4, constraints: 40 };
const METHODS = [
  { id: "points", name: "Point-based", short: "Points", color: "s1", broken: "exploded", text: "A point and its neighbors" },
  { id: "hybrid", name: "Hybrid", short: "Hybrid", color: "s2", broken: "exploded", text: "Points, and a grid that is new in each step" },
  { id: "energy", name: "Energy-based", short: "Energy", color: "s3", text: "Triangles, and the lowest energy" },
  { id: "constraints", name: "Constraint-based", short: "Rules", color: "ink", broken: "sank away", text: "Triangles, and rules for their shape" },
];

export function mount(root, { MethodLab }) {
  const row = h("div", { class: "pair" });
  root.append(row);
  const lanes = METHODS.map((method) => {
    const cell = h("div", {}, h("h3", {}, method.name));
    row.append(cell);
    const view = new View(stage(cell, `A soft beam that hangs from a wall: ${method.name}`, "low"), { flat: true, target: [0.47, -0.09, 0], fit: [0.62, 0.23] });
    const numbers = readouts(cell, { [`${method.id}-sag`]: "Hangs down", [`${method.id}-steps`]: "Small steps", [`${method.id}-time`]: "Computing time" });
    return { ...method, end: method.broken, view, numbers, watch: new Stopwatch() };
  });
  const bar = controls(root);
  const small = bar.select("Small steps for each picture", [["enough", "as many as each one needs"], ["1", "1 for all"], ["4", "4 for all"], ["20", "20 for all"]], "enough", () => restart());
  const rows = bar.select("Points across the beam", [["4", "5"], ["6", "7"], ["8", "9"]], "6", () => restart());
  const young = bar.slider("Stiffness", { min: 2, max: 10, step: 1, value: 4, format: (v) => `${v} MPa` }, () => restart());
  const inside = bar.toggle("Show what it computes with", true, draw);
  bar.button("Start again", () => restart());
  const say = caption(root);
  const chart = lineChart(root, { title: "Height of the free end", x: "Seconds", y: "Centimeters", height: 220 });
  let time;

  /** How far the formula for beams lets the end hang down. */
  function formula() {
    const stiffness = ((young.value * 1e6) / (1 - POISSON ** 2)) * (HIGH ** 3 / 12);
    return (DENSITY * HIGH * 9.81) / (8 * stiffness);
  }

  function restart() {
    for (const lane of lanes) {
      lane.lab?.free();
      lane.lab = MethodLab.beam(lane.id, HIGH, Number(rows.value), young.value * 1e6);
      lane.steps = small.value === "enough" ? (ENOUGH[lane.id] ?? lane.lab.needed(FRAME)) : Number(small.value);
      lane.triangles = lane.lab.triangles();
      const points = vectors2(lane.lab.points());
      lane.ends = points.flatMap((p, i) => (p[0] > 1 - 1e-6 ? [i] : []));
      // The point whose neighbors are drawn: in the middle of the beam.
      lane.chosen = points.reduce((best, p, i) => (Math.hypot(p[0] - 0.6, p[1]) < Math.hypot(points[best][0] - 0.6, points[best][1]) ? i : best), 0);
      lane.curve = [[0, 0]];
      lane.broken = false;
    }
    time = 0;
  }

  function tip(points, lane) {
    return lane.ends.reduce((sum, i) => sum + points[i][1], 0) / lane.ends.length;
  }

  function step(lane) {
    if (lane.broken) return;
    lane.watch.run(() => (lane.broken = !lane.lab.step(FRAME, lane.steps)));
    const low = tip(vectors2(lane.lab.points()), lane);
    if (!lane.broken && time < LONG && Math.abs(low) < LOWEST) lane.curve.push([time, 100 * low]);
  }

  function drawLane(lane) {
    const { view, lab, triangles } = lane;
    const color = colors[lane.color];
    view.clear();
    view.polygon([[-0.3, -2, 0], [0, -2, 0], [0, 2, 0], [-0.3, 2, 0]], { fill: colors.shape, lift: 5 });
    if (lane.broken) {
      view.text([0.5, -0.05, 0], lane.id === "constraints" ? "It sank away: one round of rules is too soft" : "It exploded: the steps are too long", { dx: 0, dy: 0, align: "center", color: colors.bad });
      view.flush();
      return;
    }
    const points = vectors2(lab.points());
    const net = lane.id === "energy" || lane.id === "constraints";
    const show = inside.checked;
    for (let i = 0; i < triangles.length; i += 3) {
      const corners = [0, 1, 2].map((k) => points[triangles[i + k]]);
      const fill = mix(color, colors.stage, 0.78);
      view.polygon(corners, { fill, stroke: show && net ? mix(color, colors.stage, 0.25) : fill, width: 1 });
    }
    if (show && lane.id === "hybrid") {
      const grid = lab.grid();
      let most = 0;
      for (let i = 2; i < grid.length; i += 3) most = Math.max(most, grid[i]);
      for (let i = 0; i < grid.length; i += 3) {
        const size = 0.009 * Math.sqrt(grid[i + 2] / most) + 0.002;
        const [x, y] = [grid[i], grid[i + 1]];
        view.polygon([[x - size, y - size, 0], [x + size, y - size, 0], [x + size, y + size, 0], [x - size, y + size, 0]], { fill: fade(colors.ink, 0.45), lift: 1 });
      }
    }
    if (show && lane.id === "points") for (const i of lab.neighbors(lane.chosen)) view.line(points[lane.chosen], points[i], colors.ink, 1.5, { lift: 1 });
    if (show && lane.id !== "energy") for (const p of points) view.dot(p, lane.id === "constraints" ? 1.6 : 2.2, color, { ring: false, lift: 2 });
    if (show && lane.id === "points") view.dot(points[lane.chosen], 4, colors.ink, { lift: 3 });
    view.text([0.04, -0.29, 0], lane.text, { dx: 0, dy: 0, color: colors["ink-2"] });
    view.flush();
  }

  function draw() {
    lanes.forEach(drawLane);
  }

  restart();
  return {
    redraw: draw,
    frame() {
      time += FRAME;
      lanes.forEach(step);
      draw();
      for (const lane of lanes) {
        const low = lane.broken ? NaN : -tip(vectors2(lane.lab.points()), lane);
        lane.numbers.set({
          [`${lane.id}-sag`]: lane.broken ? lane.end : `${(100 * low).toFixed(1)} cm`,
          [`${lane.id}-steps`]: lane.steps,
          [`${lane.id}-time`]: `${digits(lane.watch.value, 2)} ms`,
        });
      }
      const rest = -100 * formula();
      if (time < LONG + FRAME) {
        chart.update({ series: [
          ...lanes.map(({ short, color, curve }) => ({ name: short, color, points: curve })),
          { name: "At rest by the formula", quiet: true, points: [[0, rest], [Math.max(time, 0.1), rest]] },
        ] });
      }
      say(small.value === "enough"
        ? "Four very different programs, and nearly the same swing. The one with constraints is too soft, and the one with energies slowly loses its swing."
        : lanes.some((lane) => lane.broken)
          ? "The first two methods compute the force of now and jump ahead. When a step is longer than sound needs from point to point, the jump goes too far, and the next one even farther. The one with energies looks for the best place at the end of the step, so it can not explode. The one with rules does not explode either, but with few rounds most rules are still broken, and the beam is as soft as dough."
          : "With the same number of small steps, compare how far each beam hangs down. Constraints get stiffer with more steps.");
    },
  };
}
