// Breaks the dam with steps of many lengths, and keeps what each method makes of them.

import { lineChart } from "../chart.js";
import { choice, controls, digits, h } from "../ui.js";
import { METHODS, dam } from "../firm-water.js";

/** Milliseconds, longest first, because long steps are done quickly. */
const STEPS = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1.5, 1];
const SECONDS = 1.2;
/** Milliseconds of computing for a picture. */
const BUDGET = 10;
/** Water with more than this part of its energy from the start is not stable. */
const GAIN = 1.1;
const LIMITS = [0.1, 0.2, 0.5, 1, 2, 5];
const CHARTS = {
  error: ["Squeezed by", "Percent", true],
  rounds: ["Rounds in a step", "Rounds", false],
  work: ["Computing time for a second of water", "Milliseconds", false],
};

export function mount(root, wasm) {
  const shown = choice(root, "Chart", Object.entries(CHARTS).map(([key, [name]]) => [key, name]), "error", () => build());
  const chartRoot = h("div");
  root.append(chartRoot);
  const bar = controls(root);
  const limit = bar.slider("Squeezed by at most", { min: 0, max: LIMITS.length - 1, value: 3, format: (i) => `${LIMITS[i]} %` }, () => show());
  const cells = METHODS.map(([method]) => ["step", "rounds", "work"].map((name) => h("td", { "data-value": `${method}-longest-${name}` }, "…")));
  root.append(
    h("div", { class: "scroll-x" }, h("table", { class: "compare" },
      h("thead", {}, h("tr", {}, ...["", "Longest stable step", "Rounds", "Time"].map((text) => h("th", { scope: "col", style: "white-space: normal" }, text)))),
      h("tbody", {}, ...METHODS.map(([, name, color], i) =>
        h("tr", {}, h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name), ...cells[i]))))));

  const waiting = STEPS.flatMap((step) => METHODS.map((_, lane) => ({ lane, step })));
  const results = METHODS.map(() => []);
  let chart = null;
  let trial = null;

  function build() {
    const [title, y, log] = CHARTS[shown.value];
    chartRoot.replaceChildren();
    chart = lineChart(chartRoot, { title: `${title}, for each length of a step`, x: "Length of a step (ms)", y, log });
    show();
  }

  function show() {
    const key = shown.value;
    const most = LIMITS[limit.value];
    const series = METHODS.map(([, name, color], i) => ({
      name,
      color,
      points: results[i].filter((r) => r.stable && r[key] > 0).map((r) => [r.step, r[key]]).reverse(),
    }));
    if (key === "error") series.push({ name: "Limit", quiet: true, points: [[1, most], [12, most]] });
    chart.update({ series });
    results.forEach((found, i) => {
      const best = found.find((r) => r.stable && r.error <= most);
      const done = found.length === STEPS.length;
      const texts = best
        ? [`${best.step} ms`, best.rounds ? best.rounds.toFixed(0) : "none", `${digits(best.work, 2)} ms`]
        : Array(3).fill(done ? "–" : "…");
      texts.forEach((text, k) => (cells[i][k].textContent = text));
    });
  }

  /** One step of the trial that runs. Counts only the time of the method, not of the measuring. */
  function advance() {
    if (!trial) {
      const { lane, step } = waiting.shift();
      trial = { lane, step, run: dam(wasm, METHODS[lane][0]), left: Math.round((1000 * SECONDS) / step), done: 0, stable: true, error: 0, rounds: 0, work: 0 };
    }
    const { water, energy } = trial.run;
    const start = performance.now();
    water.step(trial.step / 1000);
    trial.work += performance.now() - start;
    trial.done++;
    trial.error += 100 * water.error();
    trial.rounds += water.rounds().reduce((a, b) => a + b);
    trial.stable = energy() < GAIN;
    if (trial.stable && trial.done < trial.left) return;
    const { lane, step, stable, done, error, rounds, work } = trial;
    results[lane].push({ step, stable, error: error / done, rounds: rounds / done, work: (1000 * work) / (done * step) });
    water.free();
    trial = null;
    show();
  }

  build();
  return {
    redraw: () => show(),
    frame() {
      const end = performance.now() + BUDGET;
      while ((trial || waiting.length) && performance.now() < end) advance();
      root.dataset.done = String(!trial && !waiting.length);
    },
  };
}
