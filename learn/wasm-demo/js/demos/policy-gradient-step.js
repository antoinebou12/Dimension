// Walks along the gradient of one round of experience: what it promises, and what really happens.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { Queue } from "../flat.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { signed } from "../reward-map.js";

/** Steps of different length, up to the longest one, as a distance in the space of all weights. */
const [POINTS, LONGEST] = [30, 3];
/** Each one plays this many groups of episodes, one group after the other. */
const [GROUPS, EPISODES] = [6, 10];

export function mount(root, { PoleSchool, StepLength }) {
  const view = new View(stage(root, "Two charts over the length of the step: the promised gain with and without clipping, and the real reward per episode", "tall"), { flat: true });
  legend(root, [["s2", "Promise of the round"], ["s1", "Promise with clipping"], ["s3", "Real reward per episode"]]);
  const say = caption(root);
  const bar = controls(root);
  const length = bar.slider("Length of the step", { min: 0, max: 1, step: 1 / POINTS, value: 0.2, format: (v) => `${(v * LONGEST).toFixed(2)}` }, () => (dirty = true));
  const before = bar.slider("Practice before", { min: 0, max: 400, step: 20, value: 200, format: (v) => `${v} s` }, () => begin());
  bar.button("Other random numbers", () => {
    seed++;
    begin();
  });
  const out = readouts(root, { plain: "Promise per action", clipped: "With clipping", held: "Actions that stopped pulling", real: "Real reward per episode" });

  const queue = new Queue(8);
  let seed = 5;
  let school = null;
  let step = null;
  let rows = [];
  let dirty = true;
  const at = (i) => (i / POINTS) * LONGEST;

  function begin() {
    school?.free();
    step?.free();
    school = new PoleSchool("ppo", "balance", seed);
    step = null;
    rows = [];
    queue.start(0);
  }

  const plotOf = (i, y) => new Plot(view, { x: [0, LONGEST], y, box: [52, i ? view.height / 2 + 26 : 26, -14, i ? -38 : view.height / 2 - 14] });
  draggable(view, () => (rows.length ? [plotOf(1, [0, 540]).handle([length.value * LONGEST, rows[Math.round(length.value * POINTS)]?.[3] ?? 0], (x) => {
    length.value = Math.max(0, Math.min(1, x / LONGEST));
    dirty = true;
  }, 60)] : []));

  function draw() {
    const index = Math.min(rows.length - 1, Math.round(length.value * POINTS));
    const list = (k) => rows.map((row, i) => [at(i), row[k]]);
    const top = Math.max(...rows.map((r) => Math.max(r[0], r[1])), 0.1);
    const low = Math.min(...rows.map((r) => r[1]), 0);
    view.clear();
    const promise = plotOf(0, [Math.max(low, -1.5 * top) * 1.05, top * 1.1]);
    promise.axes({ y: "Promised gain per action", xs: [] });
    promise.clip(() => {
      promise.line(list(0), colors.s2, 2.5);
      promise.line(list(1), colors.s1, 2.5);
    });
    const highest = (k) => rows.reduce((a, r, i) => (r[k] > rows[a][k] ? i : a), 0);
    const best = highest(1);
    promise.dot([at(best), rows[best][1]], 5, colors.s1);
    const real = plotOf(1, [0, 540]);
    real.axes({ x: "Length of the step", y: "Real reward per episode", ys: [0, 100, 200, 300, 400, 500] });
    real.line(list(3), colors.s3, 2.5);
    for (const plot of [promise, real]) plot.line([[at(index), plot.y[0]], [at(index), plot.y[1]]], fade(colors.ink, 0.5), 1.5);
    real.dot([at(index), rows[index][3]], 8, colors.s3);
    const [plain, clipped, held, reward] = rows[index];
    out.set({ plain: signed(plain), clipped: signed(clipped), held: `${Math.round(100 * held)}%`, real: reward.toFixed(0) });
    if (!queue.done) return say(`Tests step ${rows.length} of ${POINTS + 1}, with ${GROUPS * EPISODES} episodes each.`);
    const [start, end] = [rows[0][3], rows.at(-1)[3]];
    const lost = end < 0.5 * start ? `The longest step breaks the network: ${end.toFixed(0)} of ${start.toFixed(0)} points are left.` : "This time, the network survives the longest step. Try other random numbers.";
    say(`With clipping, the promise is highest at ${at(best).toFixed(1)}. Without it, it is highest at ${at(highest(0)).toFixed(1)}. ${lost}`);
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (!step) {
        const end = performance.now() + 8;
        while (!(school.seconds >= before.value && school.collected >= 60) && performance.now() < end) school.advance();
        if (!(school.seconds >= before.value && school.collected >= 60)) return say(`The network practices: ${Math.round(school.seconds)} of ${before.value} seconds.`);
        step = new StepLength(school);
        queue.start((POINTS + 1) * GROUPS, (i) => {
          const [row, group] = [Math.floor(i / GROUPS), i % GROUPS];
          rows[row] ??= [...step.promise(at(row)), 0];
          rows[row][3] += (step.real(at(row), EPISODES, group) - rows[row][3]) / (group + 1);
        });
      }
      const worked = queue.run();
      if (rows.length && (worked || dirty || view.dirty)) draw();
      dirty = view.dirty = false;
    },
  };
}
