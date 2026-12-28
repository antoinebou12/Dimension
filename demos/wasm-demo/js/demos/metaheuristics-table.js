// How often each method finds the lowest point, on all terrains.

import { colors, mix } from "../view.js";
import { Queue, box, letters, setHeight, sheet } from "../flat.js";
import { TERRAINS } from "../terrains.js";
import { caption, controls, readouts } from "../ui.js";

const METHODS = [["guess", "Guessing"], ["climb", "Climber"], ["swarm", "Swarm"], ["evolution", "Evolution"]];
const NAMES = Object.keys(TERRAINS);
/** Runs in each cell, a few at a time so that the page keeps moving. */
const [RUNS, AT_ONCE] = [100, 5];
const [TOP, HIGH] = [34, 40];

export function mount(root, { searchHits }) {
  const view = sheet(root, "A table with one row for each terrain and one column for each method");
  const say = caption(root);
  const row = controls(root);
  const size = row.slider("Numbers to find", { min: 1, max: 8, value: 2 }, () => change());
  const looks = row.slider("Looks", { min: 2, max: 4, step: 0.1, value: 3, format: (v) => String(Number((10 ** v).toPrecision(2))) }, () => change());
  const out = readouts(root, Object.fromEntries(METHODS.map(([id, name]) => [id, `${name}, average`])));
  const queue = new Queue(9);
  /** Hits by terrain and method, and the runs so far. */
  let hits = [];
  let done = [];

  function change() {
    hits = NAMES.map(() => METHODS.map(() => 0));
    done = NAMES.map(() => METHODS.map(() => 0));
    const cells = NAMES.length * METHODS.length;
    const many = Math.round(10 ** looks.value);
    queue.start((cells * RUNS) / AT_ONCE, (i) => {
      const [t, m] = [Math.floor((i % cells) / METHODS.length), i % METHODS.length];
      hits[t][m] += searchHits(METHODS[m][0], NAMES[t], size.value, many, AT_ONCE, 1 + done[t][m]);
      done[t][m] += AT_ONCE;
    });
    view.dirty = true;
  }

  const share = (t, m) => hits[t][m] / Math.max(1, done[t][m]);

  function draw() {
    setHeight(view, TOP + NAMES.length * HIGH + 12);
    view.clear();
    const { context: c, width } = view;
    const small = width < 480;
    const left = small ? 66 : 120;
    const wide = (width - left - 10) / METHODS.length;
    METHODS.forEach(([, name], m) => letters(c, name, left + (m + 0.5) * wide, 18, { size: small ? 11 : 13, color: colors.muted, weight: 400 }));
    NAMES.forEach((name, t) => {
      const y = TOP + t * HIGH;
      letters(c, TERRAINS[name].name, left - 10, y + HIGH / 2, { align: "right", size: small ? 12 : 14 });
      const best = Math.max(...METHODS.map((_, m) => share(t, m)));
      METHODS.forEach((_, m) => {
        const v = share(t, m);
        box(c, left + m * wide + 2, y + 2, wide - 4, HIGH - 4, {
          fill: mix(colors.stage, colors.s1, 0.05 + 0.85 * v),
          stroke: best > 0 && v === best ? colors.s2 : undefined, line: 2.5,
        });
        letters(c, done[t][m] ? `${Math.round(100 * v)}%` : "…", left + (m + 0.5) * wide, y + HIGH / 2, { color: v > 0.8 ? colors.stage : colors.ink });
      });
    });
    const average = (m) => NAMES.reduce((sum, _, t) => sum + share(t, m), 0) / NAMES.length;
    out.set(Object.fromEntries(METHODS.map(([id], m) => [id, `${Math.round(100 * average(m))}%`])));
    say(sentence());
  }

  function sentence() {
    if (!queue.done) return "Searching many times. The orange frame marks the best of each row.";
    const always = METHODS.filter((_, m) => NAMES.every((_, t) => share(t, m) === Math.max(...METHODS.map((_, k) => share(t, k)))));
    if (always.length) return `Here, ${always[0][1].toLowerCase()} is the best on every terrain. Change the sliders.`;
    if (size.value > 4 && share(0, 0) === 0) return "With so many numbers, guessing finds nothing any more, and every other method has a terrain where it fails.";
    return "The orange frame marks the best of each row. No column is the best in all rows.";
  }

  change();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (queue.run()) view.dirty = true;
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
