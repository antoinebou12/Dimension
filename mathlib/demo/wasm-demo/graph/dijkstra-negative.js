// One road with a negative length: a place that was done gets a shorter way afterwards.

import { View, colors, fade } from "../../demos/js/view.js";
import { caption, controls, player, stage } from "../../demos/js/ui.js";
import { LETTERS, disc, head, sign, stroke } from "./net.js";

const PLACES = [[-3.2, 0], [0, 1.05], [0, -1.05], [3.2, 1.05]];
/** One-way roads. The slider changes the length of the one from C to B. */
const ROADS = [[0, 1, 2], [0, 2, 5], [2, 1, -4], [1, 3, 1]];
const minus = (v) => String(v).replace("-", "−");

export function mount(root, lib) {
  const canvas = stage(root, "Four places with one-way roads. The road from C to B can have a negative length.", "low");
  const say = caption(root);
  const play = player(root, { label: "Step", interval: 1.8, onChange: () => explain() });
  controls(root).slider("Length of the road from C to B", { min: -4, max: 6, value: -4, format: minus }, (v) => {
    ROADS[2][2] = v;
    search();
  });
  const view = new View(canvas, { flat: true, fit: [4, 1.75], orbit: false });
  let steps = [];

  function search() {
    const run = new lib.WasmDijkstraSteps(4, new Float64Array(ROADS.flat()), 1, 0);
    steps = Array.from(run.nodes(), (node, i) => ({ node, dist: Array.from(run.distances(i)), before: Array.from(run.before(i)), waiting: Array.from(run.waiting(i)) }));
    run.free();
    play.setMax(steps.length - 1);
    explain();
  }

  function explain() {
    if (!steps.length) return;
    view.dirty = true;
    const { node, dist } = steps[play.step];
    const earlier = steps.slice(0, play.step);
    const name = LETTERS[node];
    const again = earlier.some((step) => step.node === node);
    const broken = earlier.length ? dist.findIndex((d, i) => d < earlier.at(-1).dist[i] && earlier.some((step) => step.node === i)) : -1;
    if (broken >= 0) {
      const road = ROADS.find(([a, b]) => a === node && b === broken)[2];
      const sum = `${minus(dist[node])} ${road < 0 ? "−" : "+"} ${Math.abs(road)} = ${minus(dist[broken])}`;
      const before = minus(earlier.at(-1).dist[broken]);
      return say(again
        ? `${name} is taken out a second time, now with ${minus(dist[node])}. Over ${name}, ${LETTERS[broken]} takes ${sum}, and it was done with ${before}. So ${LETTERS[broken]} goes back into the list too.`
        : `${name} is done with ${minus(dist[node])}. But now ${LETTERS[broken]} takes ${sum}, and it was already done with ${before}. The promise is broken, and ${LETTERS[broken]} goes back into the list.`);
    }
    if (again) return say(`${name} is taken out a second time, now with ${minus(dist[node])}.`);
    const last = play.step === steps.length - 1;
    say(`${name} is the nearest place in the list, with ${minus(dist[node])}.${last ? " Every place was taken out only once." : ""}`);
  }

  function draw() {
    view.clear();
    const { node, dist, before, waiting } = steps[play.step];
    const times = PLACES.map((_, i) => steps.slice(0, play.step + 1).filter((step) => step.node === i).length);
    ROADS.forEach(([a, b, length], i) => {
      const pixels = [PLACES[a], PLACES[b]].map((p) => view.project([...p, 0]));
      const used = before[b] === a;
      const waits = waiting.includes(b);
      const color = i === 2 && length < 0 ? colors.bad : used ? (waits ? colors.s2 : colors.s1) : fade(colors.ink, 0.35);
      stroke(view, pixels, color, used ? 4 : 2, { dash: used && waits ? [8, 7] : [] });
      head(view, Array.from({ length: 11 }, (_, k) => pixels[0].map((v, j) => v + ((pixels[1][j] - v) * k) / 10)), color, { part: 0.75, size: 11 });
      sign(view, pixels[0].map((v, j) => (v + pixels[1][j]) / 2), minus(length), { color: i === 2 && length < 0 ? colors.bad : colors.ink, size: 14 });
    });
    PLACES.forEach((p, i) => {
      const at = view.project([...p, 0]);
      const color = times[i] > 1 ? colors.bad : waiting.includes(i) ? colors.s2 : times[i] ? colors.s1 : colors.muted;
      disc(view, at, LETTERS[i], color, { radius: 15, ring: i === node ? colors.ink : null, hollow: !times[i] && !waiting.includes(i) });
      const up = p[1] >= 0 && i ? -1 : 1;
      if (Number.isFinite(dist[i])) sign(view, [at[0], at[1] + 32 * up], minus(dist[i]), { color, size: 16 });
    });
    view.flush();
  }

  search();
  return {
    redraw: draw,
    frame(dt) {
      play.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
