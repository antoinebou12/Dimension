// The distance along one number of the gait: a smooth line for short runs, and a wild one for long runs.

import { lineChart } from "../chart.js";
import { caption, choice, controls, readouts } from "../ui.js";
import { long } from "./learning-to-walk.js";

/** Points on each side of the middle, and the largest change of the number. */
const [HALF, WIDTH] = [60, 0.2];
const BUDGET = 5;
const NUMBERS = [["8", "Fast wave of the second muscle"], ["0", "Slow wave of the first muscle"], ["24", "Middle length of the fifth muscle"]];

export function mount(root, { WalkerTrip, walkerDistance, walkerTick }) {
  const who = choice(root, "Whose gait", [["learned", "After 100 lessons"], ["new", "A new creature"]], "learned", () => load());
  const chart = lineChart(root, { title: "How far the creature comes, if one number of its gait changes", x: "Change of the number", y: "Meters", height: 300 });
  const say = caption(root);
  const bar = controls(root);
  const time = bar.slider("Time of the run", { min: 1, max: 8, value: 2, format: (v) => `${v} s` }, () => load());
  const which = bar.select("Number", NUMBERS, "8", () => load());
  const numbers = readouts(root, { slope: "Slope at the middle", whole: "Length of the whole slope", bends: "Hilltops in this picture" });
  const tick = walkerTick();
  let points = [];
  /** Which points are still to do, from the middle to both sides. */
  let open = [];
  /** The way back through the run in the middle, as long as it is not at the start. */
  let trip = null;
  let slope = NaN;

  function load() {
    const steps = Math.round(time.value / tick);
    points = [];
    open = Array.from({ length: 2 * HALF + 1 }, (_, i) => (i % 2 ? (i + 1) / 2 : -i / 2)).map((i) => ({ change: (WIDTH * i) / HALF, steps }));
    trip?.free();
    trip = new WalkerTrip(who.value === "learned", steps, 20);
    slope = NaN;
    numbers.set({ slope: "–", whole: "–", bends: "–" });
    say("Each point is one run of the simulation.");
  }

  /** One piece of the way back. At the start, the slope is complete. */
  function goBack() {
    if (trip.back()) return;
    const all = trip.slope();
    trip.free();
    trip = null;
    slope = all[Number(which.value)];
    numbers.set({ slope: `${long(slope)} m`, whole: `${long(Math.hypot(...all))} m` });
  }

  function draw() {
    const line = [...points].sort((a, b) => a[0] - b[0]);
    const middle = points[0]?.[1] ?? 0;
    const [low, high] = [Math.min(...line.map((p) => p[1])), Math.max(...line.map((p) => p[1]))];
    // The line with this slope through the middle, as long as it stays in the picture.
    const reach = Math.min(0.08, (0.35 * Math.max(high - low, 0.2)) / Math.max(1e-9, Math.abs(slope)));
    chart.update({ series: [
      { name: "Distance", color: "s1", points: line },
      ...(trip ? [] : [{ name: "Slope at the middle", color: "s2", points: [-reach, 0, reach].map((d) => [d, middle + slope * d]) }]),
    ] });
    if (open.length) return;
    const tops = line.filter(([, y], i) => i && i < line.length - 1 && y > line[i - 1][1] && y > line[i + 1][1]).length;
    numbers.set({ bends: tops });
    say(tops < 6 ? "The line is smooth. The slope at the middle tells the truth about the points around it, so a step along it helps."
      : "The line has many small tops now. The slope at the middle is still exact, but it only belongs to the tiny piece around it. A larger step can end anywhere.");
  }

  load();
  return {
    redraw: draw,
    frame() {
      if (!open.length && !trip) return;
      const start = performance.now();
      while (trip && performance.now() - start < BUDGET) goBack();
      while (open.length && performance.now() - start < BUDGET) {
        const { change, steps } = open.shift();
        points.push([change, walkerDistance(who.value === "learned", Number(which.value), change, steps)]);
      }
      draw();
    },
  };
}
