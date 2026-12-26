// K-means and EM side by side: the same points, the same first centers, one step at a time.

import { colors, fade, mix } from "../view.js";
import { caption, choice, controls, digits, h, player, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { areaView, blend, cells, centerMark, dots, groupColors, places } from "../clusters.js";

const EXAMPLES = {
  tilted: { name: "Two long groups", k: 2, seed: 9, end: "K-means cuts through both groups. The bells have turned and lie along them." },
  nested: { name: "One inside the other", k: 2, seed: 26, end: "Two centers can only cut the plane in half. A small bell can sit in the middle of a wide one." },
  uneven: { name: "One large, two small", k: 3, seed: 6, end: "K-means draws its borders halfway between the centers, so the small groups take points from the large one. A bell knows how wide it is." },
  crossed: { name: "Three shapes", k: 3, seed: 15, end: "Every bell has its own size and direction." },
};

export function mount(root, { KmeansTrace, MixtureTrace, clusterExample, kmeansStart, kmeansCells }) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, e]) => [id, e.name]), "tilted", () => load());
  const [left, right] = [h("div", {}, h("h3", {}, "K-means")), h("div", {}, h("h3", {}, "Mixture of Gaussians"))];
  root.append(h("div", { class: "pair" }, left, right));
  const hard = areaView(stage(left, "The points in the colors of their centers, with straight borders", "low"));
  const soft = areaView(stage(right, "The points in mixed colors, and the bells as ellipses. The arrow keys choose another point", "low"));
  const steps = player(root, { label: "Step", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { round: "Round of EM", point: "The marked point belongs to", means: "K-means says", gain: "Log-likelihood since the start" });
  const chart = lineChart(root, { title: "How much the log-likelihood has grown", x: "Round", y: "Growth", height: 190 });
  const bar = controls(root);
  const wanted = bar.slider("Groups", { min: 1, max: 5, value: 2 }, () => begin());
  bar.button("Another start", () => {
    seed += 1;
    begin();
  });

  let points = new Float64Array();
  let all = [];
  let seed = 1;
  let [hardRun, softRun] = [null, null];
  /** The point with the ring. */
  let chosen = 0;
  /** The bells on the screen. They glide to their new shape. */
  let shown = null;
  let dirty = true;

  function load() {
    points = clusterExample(example.value);
    all = places(points);
    seed = EXAMPLES[example.value].seed;
    wanted.value = EXAMPLES[example.value].k;
    begin();
  }

  function begin() {
    const start = kmeansStart(points, 2, wanted.value, seed, true);
    hardRun?.free();
    softRun?.free();
    hardRun = new KmeansTrace(points, start);
    softRun = new MixtureTrace(points, 2, start);
    const last = softRun.rounds - 1;
    // Mark a point that is not sure at the end.
    const shares = atRound(last, (bells) => bells.shares(points));
    const doubt = (i) => Math.abs(Math.max(...shares.subarray(i * wanted.value, (i + 1) * wanted.value)) - 0.7);
    chosen = all.reduce((best, _, i) => (doubt(i) < doubt(best) ? i : best), 0);
    const growth = Array.from({ length: softRun.rounds }, (_, r) => [r + 1, softRun.logLikelihood(r) - softRun.logLikelihood(0)]);
    chart.update({ series: [{ name: "Growth", color: "s1", points: growth }] });
    shown = null;
    steps.restart();
    steps.setMax(2 * softRun.rounds - 1);
    dirty = true;
  }

  function atRound(round, use) {
    const bells = softRun.bells(round);
    const result = use(bells);
    bells.free();
    return result;
  }

  /** Step 0 is the start. Then the points and the groups move in turns. */
  const split = (step) => ({ round: step ? Math.floor((step - 1) / 2) : 0, moved: step > 0 && step % 2 === 0 });

  function mark(view, place) {
    view.push(200, (c) => {
      const [x, y] = view.project(place);
      c.beginPath();
      c.arc(x, y, 8, 0, 7);
      c.lineWidth = 2;
      c.strokeStyle = colors.ink;
      c.stroke();
    });
  }

  function drawHard(palette) {
    const step = Math.min(steps.step, 2 * hardRun.rounds - 1);
    const { round, moved } = split(step);
    const centers = hardRun.centers(moved ? round + 1 : round);
    const labels = step ? hardRun.labels(round) : null;
    hard.clear();
    cells(kmeansCells(centers)).forEach((cell, i) => {
      if (cell.length) hard.polygon(cell, { fill: mix(colors.stage, palette[i], 0.14), stroke: colors.muted, width: 1.2, lift: -100 });
    });
    dots(hard, all, () => 3.4, (i) => (labels ? palette[labels[i]] : colors.muted));
    places(centers).forEach((place, i) => centerMark(hard, place, palette[i], String(i + 1), { radius: 9 }));
    mark(hard, all[chosen]);
    hard.flush();
    numbers.set({ means: labels ? `100% group ${labels[chosen] + 1}` : "–" });
  }

  function drawSoft(palette) {
    const { step } = steps;
    const k = wanted.value;
    const { round } = split(step);
    const shares = step ? atRound(round, (bells) => bells.shares(points)) : null;
    soft.clear();
    for (let j = 0; j < k; j++) {
      const [x, y] = shown.means.slice(2 * j);
      const [a, , b, c] = shown.factors.slice(4 * j);
      const ring = (size) => Array.from({ length: 49 }, (_, i) => {
        const [u, v] = [size * Math.cos((i * Math.PI) / 24), size * Math.sin((i * Math.PI) / 24)];
        return [x + a * u, y + b * u + c * v, 0];
      });
      soft.polygon(ring(2), { fill: fade(palette[j], 0.1), stroke: palette[j], width: 1, lift: -20 });
      soft.polygon(ring(1), { fill: fade(palette[j], 0.16), stroke: palette[j], width: 2, lift: -10 });
      centerMark(soft, [x, y, 0], palette[j], String(j + 1), { radius: 9 });
    }
    dots(soft, all, () => 3.4, (i) => (shares ? blend(palette, shares, i, k) : colors.muted));
    mark(soft, all[chosen]);
    soft.flush();
    const own = shares && Array.from(shares.subarray(k * chosen, k * (chosen + 1)), (v, j) => [Math.round(100 * v), j + 1]);
    numbers.set({
      round: step ? `${round + 1} of ${softRun.rounds}` : "–",
      point: own ? own.filter(([v]) => v > 0).sort((a, b) => b[0] - a[0]).map(([v, j]) => `${v}% group ${j}`).join(", ") : "–",
      gain: step ? `+${digits(softRun.logLikelihood(round) - softRun.logLikelihood(0), 4)}` : "–",
    });
    chart.update({ marker: step ? round + 1 : null });
  }

  function describe() {
    const { step } = steps;
    const { round, moved } = split(step);
    if (!step) return "Both sides start with the same centers. On the right, all bells are round and equally large.";
    if (moved) return "M step: each bell moves to its points and takes their shape. A point counts as much as its share.";
    if (round < softRun.rounds - 1) return "E step: the bells share each point. A point between two bells gets a mixed color.";
    const known = wanted.value === EXAMPLES[example.value].k;
    return `Ready. K-means needed ${hardRun.rounds} rounds and EM ${softRun.rounds}. ${known ? EXAMPLES[example.value].end : ""}`;
  }

  for (const view of [hard, soft]) {
    view.canvas.addEventListener("pointerdown", (e) => {
      const [x, y] = view.unproject(e);
      const far = (i) => Math.hypot(all[i][0] - x, all[i][1] - y);
      chosen = all.reduce((best, _, i) => (far(i) < far(best) ? i : best), 0);
      dirty = true;
    });
  }
  soft.canvas.tabIndex = 0;
  soft.canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!by) return;
    e.preventDefault();
    chosen = (chosen + by + all.length) % all.length;
    dirty = true;
  });

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const { round, moved } = split(steps.step);
      const goal = atRound(moved ? round + 1 : round, (bells) => ({ means: Array.from(bells.means()), factors: Array.from(bells.factors()) }));
      shown ??= goal;
      let far = 0;
      for (const key of ["means", "factors"]) {
        shown[key] = shown[key].map((v, i) => {
          const left = goal[key][i] - v;
          far = Math.max(far, Math.abs(left));
          return Math.abs(left) < 0.004 ? goal[key][i] : v + left * (1 - Math.exp(-12 * dt));
        });
      }
      if (!dirty && !far && !hard.dirty && !soft.dirty) return;
      const palette = groupColors();
      if (dirty || hard.dirty) {
        drawHard(palette);
        say(describe());
      }
      drawSoft(palette);
      dirty = hard.dirty = soft.dirty = false;
    },
  };
}
