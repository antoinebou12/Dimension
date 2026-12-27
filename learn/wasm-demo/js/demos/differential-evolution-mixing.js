// The same setting is right for one terrain and wrong for another.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { Queue } from "../flat.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";

const CHANCES = [0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1];
const LANDS = [["canyon", "s1", "Canyon"], ["eggs", "s2", "Egg box"]];
/** Groups for each setting, a few at a time so that the page keeps moving. */
const [RUNS, AT_ONCE] = [40, 4];
const MEMBERS = 30;

export function mount(root, { evolutionHits }) {
  const view = new View(stage(root, "How often the group finds the lowest point, for each chance to take a new number"), { flat: true });
  legend(root, LANDS.map(([, color, name]) => [color, name]));
  const say = caption(root);
  const row = controls(root);
  const size = row.slider("Numbers to find", { min: 2, max: 8, value: 5 }, () => change());
  const reach = row.slider("Length of the step F", { min: 0.3, max: 1, step: 0.1, value: 0.7 }, () => change());
  const out = readouts(root, { canyon: "Best chance for the canyon", eggs: "Best chance for the egg box" });
  const queue = new Queue(9);
  let hits = [];
  let done = [];

  function change() {
    hits = LANDS.map(() => CHANCES.map(() => 0));
    done = LANDS.map(() => CHANCES.map(() => 0));
    queue.start((LANDS.length * CHANCES.length * RUNS) / AT_ONCE, (i) => {
      const [land, k] = [i % 2, Math.floor(i / 2) % CHANCES.length];
      hits[land][k] += evolutionHits(LANDS[land][0], size.value, MEMBERS, reach.value, CHANCES[k], 1200 * size.value, AT_ONCE, 1 + done[land][k]);
      done[land][k] += AT_ONCE;
    });
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [0, 1], y: [0, 1.04], box: [48, 24, -18, -40] });
    const percent = (v) => `${Math.round(100 * v)}%`;
    plot.axes({ x: "Chance to take a new number CR", y: "Groups that find the lowest point", formatX: percent, formatY: percent, ys: [0, 0.25, 0.5, 0.75, 1] });
    if (done.some((all) => all.some((n) => !n))) return;
    const shares = hits.map((all, land) => all.map((n, k) => n / done[land][k]));
    shares.forEach((all, land) => {
      plot.line(all.map((share, k) => [CHANCES[k], share]), colors[LANDS[land][1]], 3);
      all.forEach((share, k) => plot.dot([CHANCES[k], share], 4.5, colors[LANDS[land][1]]));
    });
    if (!queue.done) return say("Searching many times.");
    const best = shares.map((all) => {
      const most = Math.max(...all);
      const good = CHANCES.filter((_, k) => all[k] === most);
      return most === 0 ? "none works" : good.length > 1 ? `${percent(good[0])} to ${percent(good.at(-1))}` : percent(good[0]);
    });
    out.set({ canyon: best[0], eggs: best[1] });
    const both = CHANCES.some((_, k) => shares[0][k] > 0.9 && shares[1][k] > 0.9);
    say(both ? "With so few numbers, some settings work for both terrains. Take more numbers." : "No setting is good for both. In the canyon, all numbers must change together. In the egg box, it is better to change one at a time.");
  }

  change();
  return {
    redraw: draw,
    frame() {
      if (queue.run()) view.dirty = true;
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
