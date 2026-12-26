// K-means one step at a time in 2D. The reader drags centers and points.

import { colors, draggable, fade, mix } from "../view.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { areaView, cells, centerMark, dots, groupColors, inside, places } from "../clusters.js";

/** The number of groups to look for, and a start that shows something. */
const EXAMPLES = {
  groups: { name: "Three groups", k: 3, seed: 6 },
  uneven: { name: "One large, two small", k: 3, seed: 2 },
  moons: { name: "Two moons", k: 2, seed: 3 },
  none: { name: "No groups at all", k: 5, seed: 4 },
};
const VERDICTS = {
  groups: "The three groups are far apart and equally large. That is easy for k-means.",
  uneven: "The spread is smaller if the large group is cut in two and the small ones share a center, so that is what k-means prefers.",
  moons: "An area always has straight borders. No center can hold a moon together.",
  none: "There are no groups here, but k-means still gives an answer. It does not warn you.",
};

const count = (list) => list.reduce((sum, v) => sum + (v ? 1 : 0), 0);
const differ = (a, b) => count(Array.from(a, (v, i) => v !== b?.[i]));

export function mount(root, { KmeansTrace, clusterExample, kmeansStart, kmeansCells }) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, e]) => [id, e.name]), "groups", () => load());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "Points and centers with their areas. The keys 1 to 5 pick a center, and the arrow keys move it", "grab");
  canvas.tabIndex = 0;
  left.append(h("p", { class: "units" }, "Drag a center or a point. Or pick a center with the keys 1 to 5 and move it with the arrow keys."));
  const numbers = readouts(right, { round: "Round", changed: "Points that changed", spread: "Spread", work: "Distances so far", all: "Without the bounds" });
  const chart = lineChart(right, { title: "Spread in each round", x: "Round", y: "Spread", height: 190 });
  const steps = player(root, { label: "Step", interval: 0.9, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const wanted = bar.slider("Centers", { min: 1, max: 5, value: 3 }, () => begin());
  bar.button("Another start", () => {
    seed += 1;
    begin();
  });
  const bounds = bar.toggle("Show the bounds", false, () => (dirty = true));
  const key = h("div", { hidden: true });
  root.append(key);
  legend(key, [["muted", "Pale points: skipped, without a single distance"], ["ink", "Black point: its center is inside of the solid circle, and all other centers are outside of the dashed one"]]);

  const view = areaView(canvas);
  let points = new Float64Array();
  let start = new Float64Array();
  let trace = null;
  let seed = 1;
  /** The center that the arrow keys move, and the point that shows its bounds. */
  let chosen = 0;
  let probe = 0;
  let touched = false;
  /** Where the centers are on the screen. They glide to their new place. */
  let shown = [];
  let dirty = true;

  function load() {
    const { k, seed: first } = EXAMPLES[example.value];
    points = clusterExample(example.value);
    seed = first;
    wanted.value = k;
    begin();
  }

  function begin() {
    start = kmeansStart(points, 2, wanted.value, seed, false);
    touched = false;
    chosen = Math.min(chosen, wanted.value - 1);
    shown = places(start);
    steps.restart();
    run(0);
  }

  function run(step) {
    trace?.free();
    trace = new KmeansTrace(points, start);
    const spreads = Array.from({ length: trace.rounds }, (_, r) => [r + 1, trace.spread(r)]);
    chart.update({ series: [{ name: "Spread", color: "s1", points: spreads }] });
    steps.setMax(2 * trace.rounds - 1, step);
    dirty = true;
  }

  /** Step 0 is the start. Then the points and the centers move in turns. */
  function now() {
    const { step } = steps;
    const round = step ? Math.floor((step - 1) / 2) : 0;
    const moved = step > 0 && step % 2 === 0;
    return { step, round, moved, at: moved ? round + 1 : round };
  }

  /** The current centers become the new start, with one of them in another place. */
  function moveCenter(i, place) {
    start = trace.centers(now().at);
    start.set(inside(place), 2 * i);
    chosen = i;
    touched = true;
    shown = places(start);
    run(1);
    steps.go(1);
  }

  draggable(view, () => {
    const centers = places(trace.centers(now().at)).map((at, i) => ({ at, reach: 26, move: (to) => moveCenter(i, to) }));
    const others = places(points).map((at, i) => ({
      at,
      reach: 9,
      move: (to) => {
        points.set(inside(to), 2 * i);
        probe = i;
        touched = true;
        run(steps.step);
        steps.go(steps.step);
      },
    }));
    return [...centers, ...others];
  });
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-0.15, 0], ArrowRight: [0.15, 0], ArrowUp: [0, 0.15], ArrowDown: [0, -0.15] }[e.key];
    const number = Number(e.key);
    if (by) {
      const [x, y] = places(trace.centers(now().at))[chosen];
      moveCenter(chosen, [x + by[0], y + by[1]]);
    } else if (number >= 1 && number <= wanted.value) {
      chosen = number - 1;
    } else {
      return;
    }
    e.preventDefault();
    dirty = true;
  });
  for (const event of ["focus", "blur"]) canvas.addEventListener(event, () => (dirty = true));

  function describe({ step, round, moved }, settled) {
    if (!step) {
      numbers.set({ round: "–", changed: "–", spread: "–", work: "–", all: "–" });
      return "The start: a few of the points become the first centers. No point has a group yet.";
    }
    const labels = trace.labels(round);
    const changed = round ? differ(labels, trace.labels(round - 1)) : labels.length;
    numbers.set({
      round: `${round + 1} of ${trace.rounds}`,
      changed,
      spread: digits(trace.spread(round), 4),
      work: trace.distances(round),
      all: (round + 1) * labels.length * wanted.value,
    });
    if (moved) {
      const next = differ(labels, trace.labels(round + 1));
      const who = next === 1 ? "One point is" : `${next || "No"} points are`;
      return `Every center moves to the average of its points. ${who} now in the area of another center.`;
    }
    if (settled) {
      return `The bounds skip ${count(settled)} of ${labels.length} points in this step. ${round ? `${changed} of the others change their group.` : "In the first round, nothing is known yet."}`;
    }
    if (round === trace.rounds - 1) {
      const known = !touched && wanted.value === EXAMPLES[example.value].k;
      return `Ready after ${round + 1} rounds: every center is the average of its points. ${known ? VERDICTS[example.value] : ""}`;
    }
    if (!round) return touched ? "You moved something, so k-means starts again from here. Press Play to go on." : "Every point joins its nearest center and takes its color.";
    return changed === 1 ? "One point joins another center, because that one is nearer now." : `${changed} points join another center, because that one is nearer now.`;
  }

  function drawBounds(at, place) {
    const [upper, lower] = trace.bounds(at).subarray(2 * probe, 2 * probe + 2);
    if (!Number.isFinite(upper)) return;
    const [x, y, , k] = view.project(place);
    for (const [radius, dash] of [[upper, []], [lower, [6, 5]]]) {
      view.push(60, (c) => {
        c.beginPath();
        c.arc(x, y, Math.max(0, radius) * k, 0, 7);
        c.setLineDash(dash);
        c.strokeStyle = colors.ink;
        c.lineWidth = 1.5;
        c.stroke();
        c.setLineDash([]);
      });
    }
    view.dot(place, 6, colors.ink, { lift: 61 });
  }

  function draw() {
    const state = now();
    const { step, round, at } = state;
    const palette = groupColors();
    const all = places(points);
    const labels = step ? trace.labels(round) : null;
    // The bounds say who looks for a new center in the step on the screen, or in the next one.
    const settled = bounds.checked && step ? trace.settled(at) : null;
    view.clear();
    const flat = Float64Array.from(shown.flatMap(([x, y]) => [x, y]));
    cells(kmeansCells(flat)).forEach((cell, i) => {
      if (cell.length) view.polygon(cell, { fill: mix(colors.stage, palette[i], step ? 0.14 : 0.05), stroke: colors.muted, width: 1.2, lift: -100 });
    });
    const before = Array.from({ length: at }, (_, r) => places(trace.centers(r)));
    shown.forEach((place, i) => {
      const color = mix(palette[i], colors.ink, 0.35);
      view.path([...before.map((centers) => centers[i]), place], color, 2, { lift: 50 });
      for (const centers of before) view.dot(centers[i], 3, color, { ring: false, lift: 50 });
      centerMark(view, place, palette[i], String(i + 1), { chosen: i === chosen && document.activeElement === canvas });
    });
    dots(view, all, (i) => (settled && !settled[i] ? 5 : 4), (i) => {
      const color = labels ? palette[labels[i]] : colors.muted;
      return settled?.[i] ? fade(color, 0.28) : color;
    });
    if (settled) drawBounds(at, all[probe]);
    key.hidden = !settled;
    view.flush();
    say(describe(state, settled));
    chart.update({ marker: step ? round + 1 : null });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const goal = places(trace.centers(now().at));
      const far = Math.max(...goal.map((p, i) => Math.hypot(p[0] - shown[i][0], p[1] - shown[i][1])));
      if (far > 0) {
        const part = far < 0.01 ? 1 : 1 - Math.exp(-11 * dt);
        shown = shown.map((p, i) => p.map((v, k) => (part === 1 ? goal[i][k] : v + (goal[i][k] - v) * part)));
      }
      if (dirty || view.dirty || far > 0) draw();
      dirty = view.dirty = false;
    },
  };
}
