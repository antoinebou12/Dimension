// A picture of a ball, and a search for the light and the material that made it.

import { lineChart } from "../chart.js";
import { Pixels, divergingTable } from "../pixels.js";
import { View } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

const SIDE = 64;
/** The most steps of a search, and the milliseconds for it in each frame. */
const [STEPS, BUDGET] = [1000, 6];
/** With a smaller typical difference than this, the search is over. No eye could see it. */
const EQUAL = 2e-4;
/** The change of the numbers in each step. Small and bright highlights need more care. */
const RATES = { plastic: 0.06, matte: 0.06, metal: 0.03 };
const DEGREE = Math.PI / 180;
const COLORS = [["orange", "Orange", [0.7, 0.25, 0.1]], ["blue", "Blue", [0.1, 0.3, 0.7]], ["green", "Green", [0.2, 0.55, 0.2]], ["white", "White", [0.8, 0.8, 0.8]]];
const LIGHTS = [["warm", "Warm", [1, 0.875, 0.625]], ["white", "White", [1, 1, 1]], ["cold", "Cold", [0.6, 0.8, 1]]];
/** What the search starts from: a gray ball below a white light. The reader chooses the rest. */
const GUESS = [2, 2, 2, 0.5, 0.5, 0.5];
const NAMES = ["Light, to the right", "Light, up", "Light, red", "Light, green", "Light, blue", "Color, red", "Color, green", "Color, blue", "Roughness"];
const angle = (v) => `${v}°`.replace("-", "−");
const number = (v) => v.toFixed(2).replace("-", "−");
const find = (list, id) => list.find(([key]) => key === id)[2];

export function mount(root, { SceneSearch }) {
  const material = choice(root, "Material", [["plastic", "Plastic"], ["matte", "Chalk"], ["metal", "Metal"]], "plastic", () => restart());
  const row = h("div", { class: "quad" });
  root.append(row);
  const picture = (title, label) => {
    const cell = h("div", {}, h("h3", {}, title));
    row.append(cell);
    return new View(stage(cell, label, "square"), { orbit: false });
  };
  const views = [
    picture("The photo", "The picture that the search has to explain"),
    picture("The guess", "The picture of the current guess"),
    picture("The difference", "Where the guess is too bright and where it is too dark"),
    picture("What pixels ask for", "Which pixels want the chosen number to grow, and which ones to shrink"),
  ];
  legend(root, [["high", "Too bright, or wants the number to grow"], ["low", "Too dark, or wants it to shrink"]]);
  const say = caption(root);
  const bar = controls(root);
  const play = bar.button("Pause", () => run(!playing));
  play.classList.add("play");
  bar.button("One step", () => (run(false), step()));
  bar.button("Start again", () => restart());
  const asks = bar.select("Last picture for", NAMES.map((name, i) => [String(i), name]), "0", () => (dirty = true));
  const photo = controls(root);
  const right = photo.slider("Photo: light to the right", { min: -80, max: 80, value: 40, format: angle }, () => restart());
  const up = photo.slider("Photo: light up", { min: -60, max: 70, value: 29, format: angle }, () => restart());
  const power = photo.slider("Photo: strength of the light", { min: 1, max: 8, step: 0.25, value: 4 }, () => restart());
  const rough = photo.slider("Photo: roughness", { min: 0.15, max: 1, step: 0.05, value: 0.35, format: (v) => v.toFixed(2) }, () => restart());
  const light = photo.select("Photo: light", LIGHTS.map(([id, name]) => [id, name]), "warm", () => restart());
  const paint = photo.select("Photo: color of the ball", COLORS.map(([id, name]) => [id, name]), "orange", () => restart());
  const guess = photo.slider("First guess: light to the right", { min: -80, max: 80, value: -35, format: angle }, () => restart());
  const blunt = photo.slider("First guess: roughness", { min: 0.15, max: 1, step: 0.05, value: 0.7, format: (v) => v.toFixed(2) }, () => restart());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, side] = [h("div"), h("div")];
  pair.append(left, side);
  const table = h("table", { class: "compare" });
  left.append(h("div", { class: "scroll-x" }, table));
  const chart = lineChart(side, { title: "Difference between photo and guess", x: "Step", y: "Difference", log: true, height: 250 });
  const numbers = readouts(side, { steps: "Steps", off: "Typical difference", time: "Time for a step" });

  const images = views.map(() => new Pixels(SIDE, SIDE));
  const watch = new Stopwatch();
  let search = null;
  let truth = [];
  let points = [];
  let playing = false;
  /** Steps in the picture on the screen. */
  let steps = 0;
  /** Typical difference between both pictures before the last step. */
  let off = 0;
  /** Whether the last search is over. */
  let over = false;
  let dirty = true;

  function run(on) {
    playing = on;
    play.textContent = on ? "Pause" : "Play";
    if (on && over) restart();
  }

  function restart() {
    const strength = find(LIGHTS, light.value).map((v) => v * power.value);
    truth = [right.value * DEGREE, up.value * DEGREE, ...strength, ...find(COLORS, paint.value), rough.value];
    search?.free();
    search = new SceneSearch(SIDE, material.value, new Float64Array(truth), new Float64Array([guess.value * DEGREE, 0, ...GUESS, blunt.value]));
    images[0].rgba(search.picture(true));
    [off] = search.slope();
    points = [];
    watch.value = 0;
    dirty = true;
    over = false;
    run(true);
  }

  function step() {
    const at = search.steps;
    off = watch.run(() => search.step(1, RATES[material.value]));
    if (at % 5 === 0) points.push([at, off]);
    over = off < EQUAL || search.steps >= STEPS;
    if (over) run(false);
    dirty = true;
  }

  function diverge(image, values, most) {
    const color = divergingTable();
    image.paint((i) => color(values[i] / most));
  }

  const largest = (values) => values.reduce((a, b) => Math.max(a, Math.abs(b)), 0);

  function draw() {
    const scene = search.scene();
    images[1].rgba(search.picture(false));
    diverge(images[2], search.difference(), 0.3);
    const pulls = search.pull(Number(asks.value));
    // At the end, nearly nothing is left to ask for.
    diverge(images[3], pulls, Math.max(2e-3, largest(pulls)));
    views.forEach((view, i) => {
      view.clear();
      images[i].fit(view, { smooth: true });
    });

    const place = (v, i) => (i < 2 ? angle(Math.round(v / DEGREE)) : number(v));
    const hidden = (i) => material.value === "matte" && i === 8;
    const rows = NAMES.map((name, i) => [name, place(truth[i], i), hidden(i) ? "not in the picture" : place(scene[i], i)]);
    for (const [c, name] of ["red", "green", "blue"].entries()) rows.push([`Light × color, ${name}`, number(truth[2 + c] * truth[5 + c]), number(scene[2 + c] * scene[5 + c])]);
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, ""), h("th", {}, "Photo"), h("th", {}, "Guess"))),
      h("tbody", {}, ...rows.map(([name, ...values]) => h("tr", {}, h("th", {}, name), ...values.map((v) => h("td", {}, v))))));
    chart.update({ series: [{ name: "Difference", color: "s1", points: points.length ? points : [[0, off]] }] });
    numbers.set({ steps: search.steps, off: digits(off, 2), time: watch.value ? `${digits(watch.value, 2)} ms` : "–" });

    const wrong = truth.some((v, i) => !hidden(i) && Math.abs(scene[i] - v) > (i < 2 ? 3 * DEGREE : 0.1 * v));
    say(!over ? "Each step draws the guess on a tape, compares it with the photo, and goes back through the drawing. Then all nine numbers change a little."
      : off > 0.05 && (material.value === "matte" || blunt.value > 0.3) ? "The search is stuck: small changes of the nine numbers hardly help any more. Another first guess can lead to the photo."
      : off > 0.05 ? "The search is stuck in a local minimum. At the start, the highlight of the guess did not touch the one in the photo, so no pixel told the light where to go. The guess became dull instead, and from there it finds no way out."
        : wrong ? "Both pictures look the same, but the light in the table is not the one of the photo. Only its product with the color of the ball is right. What tells them apart is missing in this photo, or too weak."
          : "Both pictures look the same, and all numbers are close to those of the photo.");
  }

  restart();
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) run(false);
  return {
    redraw: () => (dirty = true),
    frame() {
      // Steps and drawing take turns, so that no frame gets too long.
      if (dirty || views.some((view) => view.dirty)) draw();
      else for (const start = performance.now(); playing && performance.now() - start < BUDGET; ) step();
      dirty = steps !== search.steps;
      steps = search.steps;
      for (const view of views) view.dirty = false;
    },
  };
}
