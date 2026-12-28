// A throw over a wall. The distance jumps, and the slope of each throw does not know it.

import { lineChart } from "../chart.js";
import { groups, strokePath } from "../fields.js";
import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";

const WALL = 8;
const CLIMB = 80;
const degrees = (v) => `${digits(v)}°`;
const slopeText = (v) => `${digits(v, 2).replace("-", "−")} m per degree`;

export function mount(root, { ThrowYard }) {
  const guide = choice(root, "What the thrower follows", [["slopes", "Mean of the slopes"], ["distances", "Which throws went far"]], "slopes", () => search(true));
  const canvas = stage(root, "Throws with slightly different angles towards a wall. Some fly over it.", "low");
  legend(root, [["s1", "Flies over the wall"], ["s2", "Hits the wall"]]);
  const steps = player(root, { label: "Step", onChange: () => show(), interval: 0.07 });
  const say = caption(root);
  const bar = controls(root);
  const start = bar.slider("First angle", { min: 10, max: 80, value: 25, format: degrees }, () => search(false));
  const spread = bar.slider("How much the angle varies", { min: 1, max: 15, value: 6, format: degrees }, () => load());
  const height = bar.slider("Height of the wall", { min: 0, max: 6, step: 0.25, value: 3, format: (v) => `${v} m` }, () => load());
  const throws = bar.slider("Throws for each step", { min: 2, max: 200, value: 30 }, () => search(false));
  let seed = 1;
  bar.button("Other throws", () => ((seed += 1), search(true)));
  const chart = lineChart(root, { title: "How far a throw goes", x: "Angle in degrees", y: "Meters", height: 240 });
  const numbers = readouts(root, { angle: "Angle", mean: "Mean distance", truth: "True slope of the mean", slopes: "Mean of the slopes", distances: "From the distances" });
  const view = new View(canvas, { flat: true, orbit: false, target: [8, 3.1, 0], fit: [8.7, 3.9] });
  let yard = null;
  let curve = [];
  let angles = [];
  let ways = [];

  function load() {
    yard?.free();
    yard = new ThrowYard(WALL, height.value);
    curve = groups(yard.curve(spread.value, 91), 3);
    search(false);
  }

  function search(fresh) {
    angles = [...yard.climb(start.value, spread.value, throws.value, CLIMB, guide.value === "slopes", seed)];
    if (fresh) steps.restart();
    steps.setMax(CLIMB, CLIMB);
  }

  function show() {
    if (!yard) return;
    const angle = angles[steps.step];
    const [mean, truth] = yard.average(angle, spread.value);
    // The same estimates as in the search, but with throws of their own.
    const [distances, slopes, ...thrown] = yard.estimate(angle, spread.value, throws.value, seed + 7 * steps.step);
    ways = thrown.slice(0, 40).map((a) => groups(yard.path(a), 2));
    numbers.set({ angle: degrees(angle), mean: `${digits(mean)} m`, truth: slopeText(truth), slopes: slopeText(slopes), distances: slopeText(distances) });
    chart.update({ marker: angle, series: [
      { name: "One throw", quiet: true, points: curve.map(([a, one]) => [a, one]) },
      { name: "Mean", color: "s3", points: curve.map(([a, , many]) => [a, many]) },
    ] });
    const stopped = ways.filter((way) => way.at(-1)[0] === WALL).length;
    say(steps.step === 0 ? "Each throw has a slightly different angle. The question is whether a larger angle would go further on average."
      : guide.value === "slopes" && stopped > ways.length / 2 ? "Most balls hit the wall and fall down at its foot. For each of them, a small change of the angle changes nothing, so its slope is 0. Nobody hears that a jump is close."
        : guide.value === "slopes" ? "Here most balls fly freely, and the mean of their slopes is a good guide with little noise."
          : "Throws with a larger angle than the mean went further, so the angle grows. This needs no slope of the simulation, only the distances.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    view.line([0, 0, 0], [17, 0, 0], colors.muted, 2);
    for (const way of ways) {
      const over = way.at(-1)[0] !== WALL;
      strokePath(view, way, fade(over ? colors.s1 : colors.s2, 0.45), 1.5, { lift: over ? 1 : 2 });
      view.dot([way.at(-1)[0], 0, 0], 3.5, over ? colors.s1 : colors.s2, { lift: 4, ring: false });
    }
    if (height.value) view.line([WALL + 0.12, 0, 0], [WALL + 0.12, height.value, 0], colors.ink, 6, { lift: 3 });
    view.dot([0, 0, 0], 6, colors.ink, { lift: 5 });
    view.flush();
  }

  load();
  steps.restart();
  steps.setMax(CLIMB, 0);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
