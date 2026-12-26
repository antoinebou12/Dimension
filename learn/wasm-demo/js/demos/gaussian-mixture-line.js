// Bell curves over a line, their sum, and how they share each place. With equal narrow bells, the
// shares become the hard borders of k-means.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, h, player, stage } from "../ui.js";
import { blend, groupColors } from "../clusters.js";

const [LOW, HIGH] = [0, 12];
const PLACES = Float64Array.from({ length: 481 }, (_, i) => LOW + ((HIGH - LOW) * i) / 480);

/** Four digits without a power of ten where that is possible. */
const short = (v) => (v === 0 || v >= 0.0001 ? v.toFixed(4) : v.toExponential(1));
const percent = (v) => `${(100 * v).toFixed(1)}%`;

export function mount(root, { MixtureBells, MixtureTrace, mixtureExample, kmeansStart }) {
  const mode = choice(root, "Bells", [["fit", "Fit the points with EM"], ["equal", "Equal bells"]], "fit", () => change());
  const canvas = stage(root, "Bell curves with their sum, and below them how the bells share each place. The arrow keys move the marked place", "tall");
  canvas.tabIndex = 0;
  const table = h("tbody");
  const place = h("caption", { class: "units" });
  root.append(h("table", { class: "shares" }, place, table));
  const formula = h("p", { class: "units", "data-value": "formula" });
  root.append(formula);
  const fitting = h("div");
  const shaping = h("div", { hidden: true });
  root.append(fitting, shaping);
  const steps = player(fitting, { label: "Step", interval: 0.5, onChange: () => (dirty = true) });
  controls(fitting).button("Another start", () => {
    seed += 1;
    begin();
  });
  const width = controls(shaping).slider("Width of all bells", { min: 0.05, max: 1.5, step: 0.05, value: 1, format: (v) => v.toFixed(2) }, () => (dirty = true));
  const say = caption(root);

  const view = new View(canvas, { flat: true });
  const points = mixtureExample("line");
  const means = [2.4, 5.6, 9.2];
  let seed = 3;
  let trace = null;
  /** The marked place. */
  let x = 7.8;
  let dirty = true;

  function begin() {
    trace?.free();
    trace = new MixtureTrace(points, 1, kmeansStart(points, 1, means.length, seed, true));
    steps.restart();
    steps.setMax(2 * trace.rounds - 1);
    dirty = true;
  }

  function change() {
    fitting.hidden = mode.value !== "fit";
    shaping.hidden = !fitting.hidden;
    dirty = true;
  }

  const round = () => Math.floor((steps.step - 1) / 2);

  /** The bells on the screen, and those that gave the points their shares. */
  function current() {
    if (mode.value === "equal") {
      const k = means.length;
      const bells = new MixtureBells(1, new Float64Array(k).fill(1 / k), Float64Array.from(means), new Float64Array(k).fill(width.value ** 2));
      return { bells, shares: bells.shares(points) };
    }
    const { step } = steps;
    if (!step) return { bells: trace.bells(0), shares: null };
    const asked = trace.bells(round());
    const shares = asked.shares(points);
    asked.free();
    return { bells: trace.bells(step % 2 ? round() : round() + 1), shares };
  }

  /** The upper plot has the curves, and the lower one the shares from 0 to 100%. */
  function plots(highest) {
    const edge = view.height * 0.6;
    const x = [LOW, HIGH];
    return [new Plot(view, { x, y: [0, highest * 1.08], box: [44, 24, -14, edge - 30] }), new Plot(view, { x, y: [0, 1], box: [44, edge + 12, -14, -34] })];
  }

  function describe() {
    if (mode.value === "equal") {
      if (width.value > 0.4) return "All bells have the same width and the same weight. Make them narrow, and watch the soft borders below.";
      return width.value > 0.15 ? "The borders are getting hard." : "Almost every point belongs to one bell now, the nearest one. That is what k-means does.";
    }
    const { step } = steps;
    if (!step) return "The start: three equal bells on three of the points.";
    if (step % 2 === 0) return "M step: each bell takes the weight, the middle and the width of its points.";
    return round() === trace.rounds - 1 ? `Ready after ${trace.rounds} rounds. The black sum follows the points.` : "E step: each point asks which bells are high at its place, and takes a mixed color.";
  }

  function draw() {
    const palette = groupColors();
    const k = means.length;
    const { bells, shares } = current();
    const parts = bells.parts(PLACES);
    const split = bells.shares(PLACES);
    const curve = (j) => Array.from(PLACES, (at, i) => [at, parts[i * k + j]]);
    const sum = Array.from(PLACES, (at, i) => [at, parts.subarray(i * k, (i + 1) * k).reduce((a, b) => a + b, 0)]);
    const [upper, lower] = plots(Math.max(...sum.map((p) => p[1])));

    view.clear();
    upper.axes({ y: "Density" });
    for (let j = 0; j < k; j++) {
      upper.band(curve(j).map(([at, v]) => [at, 0, v]), fade(palette[j], 0.16));
      upper.line(curve(j), palette[j], 2);
    }
    upper.line(sum, colors.ink, 2);
    points.forEach((at, i) => {
      const px = upper.px(at);
      upper.stroke([[px, upper.bottom + 20], [px, upper.bottom + 32]], shares ? blend(palette, shares, i, k) : colors.muted, 1.5);
    });
    const base = new Float64Array(PLACES.length);
    for (let j = 0; j < k; j++) {
      lower.band(Array.from(PLACES, (at, i) => [at, base[i], (base[i] += split[i * k + j])]), palette[j]);
    }
    lower.axes({ x: "Place x", ys: [0, 0.5, 1], formatY: (v) => `${100 * v}%`, grid: false });
    const middles = bells.means();
    const own = bells.table(Float64Array.of(x));
    if (mode.value === "equal") middles.forEach((at, j) => upper.dot([at, parts[Math.round(((at - LOW) / (HIGH - LOW)) * 480) * k + j]], 7, palette[j]));
    for (const plot of [upper, lower]) plot.stroke([[plot.px(x), plot.top], [plot.px(x), plot.bottom]], colors.ink, 1.5, [5, 4]);
    upper.label(upper.px(x) + 6, upper.top + 4, `x = ${x.toFixed(1)}`);
    bells.free();

    const row = (name, at, format) => h("tr", {}, h("th", { scope: "row" }, name), ...middles.keys().map((j) => h("td", {}, format(own[4 * j + at]))));
    place.textContent = `The numbers at the place x = ${x.toFixed(1)}`;
    table.replaceChildren(
      h("tr", {}, h("th", { scope: "row" }, "Bell"), ...middles.keys().map((j) => h("th", { scope: "col", style: `color: ${palette[j]}` }, `${j + 1}`))),
      row("Weight w", 0, (v) => v.toFixed(3)),
      row("Density N(x)", 1, short),
      row("w · N(x)", 2, short),
      row("Share", 3, percent),
    );
    const best = middles.reduce((b, _, j) => (own[4 * j + 3] > own[4 * b + 3] ? j : b), 0);
    const products = Array.from(middles.keys(), (j) => short(own[4 * j + 2]));
    formula.textContent = `Share of bell ${best + 1} = ${products[best]} / (${products.join(" + ")}) = ${percent(own[4 * best + 3])}`;
    say(describe());
  }

  draggable(view, () => {
    const [upper] = plots(1);
    const handles = [{ ...upper.handle([x, 0.5], (at) => mark(at)), reach: 1e4 }];
    if (mode.value === "equal") {
      const highest = 1 / (3 * width.value * Math.sqrt(2 * Math.PI));
      const [plot] = plots(highest);
      means.forEach((at, j) => handles.push(plot.handle([at, highest], (to) => {
        means[j] = Math.max(LOW + 0.2, Math.min(HIGH - 0.2, to));
        dirty = true;
      }, 24)));
    }
    return handles;
  });
  function mark(at) {
    x = Math.round(10 * Math.max(LOW, Math.min(HIGH, at))) / 10;
    dirty = true;
  }
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: -0.1, ArrowRight: 0.1 }[e.key];
    if (!by) return;
    e.preventDefault();
    mark(x + by);
  });

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (mode.value === "fit") steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
