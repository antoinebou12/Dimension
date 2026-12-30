// Build an optimizer from three parts, and compare it with the last ones that you have built.

import { colors, draggable } from "../view.js";
import { Ground } from "../ground.js";
import { Relief } from "../relief.js";
import { drawGoal, drawWay, percent, plain, walk } from "../adam-walk.js";
import { lineChart } from "../chart.js";
import { algorithm, caption, choice, controls, h, player } from "../ui.js";

const NARROW = 50;
const STEPS = 120;
const KEEP = 0.9;
/** Methods with a name, as remember, measure and correct. */
const KNOWN = [["100", "Momentum"], ["010", "RMSprop"], ["111", "Adam"]];
const NAMES = { "000": "Gradient descent", ...Object.fromEntries(KNOWN), "101": "Momentum, corrected", "011": "RMSprop, corrected", "110": "Adam, not corrected" };
/** What the inventors take for the part of the size that stays. */
const PAPERS = { "010": 0.9, "111": 0.999 };
const RATES = [0.002, 0.005, 0.01, 0.015, 0.02, 0.025, 0.03, 0.035, 0.04, 0.05, 0.07, 0.1, 0.15, 0.2, 0.3, 0.5, 0.7, 1];
const SLOTS = ["s2", "s1", "g4", "s3"];
/** What can stay of the size, and the rest. */
const PARTS = { 0.9: "0.1", 0.99: "0.01", 0.999: "0.001" };

const colorOf = (slot) => colors[slot] ?? getComputedStyle(document.documentElement).getPropertyValue(`--${slot}`).trim();
const times = (v) => `${plain(v)} times`;

export function mount(root, wasm) {
  const known = choice(root, "Known methods", [["000", NAMES["000"]], ...KNOWN], "000", (id) => preset(id));
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Ground(left, "A long and narrow valley with the ways of the optimizers that were built so far. The start can be dragged", { className: "tall", yaw: 0.25 });
  const relief = new Relief(view, wasm.landscapePicture);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.07, onChange: () => show() });

  const parts = controls(side);
  const toggles = ["Remember the direction", "Measure the size", "Correct the start"].map((label) => parts.toggle(label, false, () => build()));
  const rule = h("div");
  const body = h("tbody");
  side.append(rule, h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["Built so far", "Step size", "Height"].map((name) => h("th", { scope: "col" }, name)))), body));

  const row = controls(root);
  const rate = row.slider("Step size α", { min: 0, max: RATES.length - 1, value: 0, format: (i) => String(RATES[i]) }, (i) => {
    rates[current() === "000" ? "slope" : "other"] = RATES[i];
    change();
  });
  const keep = row.select("Of the size stays", Object.keys(PARTS).map((v) => [v, percent(Number(v))]), "0.9", () => change());
  const noise = row.slider("Noise in the slope", { min: 0, max: 0.5, step: 0.05, value: 0, format: (v) => (v ? v.toFixed(2) : "none") }, () => change());
  row.button("Other noise", () => {
    seed += 1;
    if (!noise.value) noise.value = 0.2;
    change();
  });
  const below = h("div", { class: "long-names" });
  root.append(below);
  const chart = lineChart(below, { title: "Height above the lowest point", x: "Steps", y: "Height", log: true, height: 240 });

  /** The slope alone needs its own step size, because it is multiplied by it and not divided by a size. */
  const rates = { slope: 0.03, other: 0.1 };
  /** The last optimizers, the present one at the end. */
  let built = [];
  let start = [-4.2, 1.5];
  let seed = 1;

  const current = () => {
    const [remember, measure, correct] = toggles.map((t) => t.checked);
    return [remember, measure, correct && (remember || measure)].map(Number).join("");
  };

  function preset(id) {
    toggles.forEach((toggle, i) => (toggle.checked = id[i] === "1"));
    if (PAPERS[id]) keep.value = String(PAPERS[id]);
    build();
  }

  /** Takes the parts as they are switched, and runs again from the start. */
  function build() {
    const id = current();
    toggles[2].disabled = !toggles[0].checked && !toggles[1].checked;
    known.value = id;
    rate.value = RATES.indexOf(id === "000" ? rates.slope : rates.other);
    const old = built.findIndex((one) => one.id === id);
    const one = old >= 0 ? built.splice(old, 1)[0] : { id, slot: SLOTS.find((slot) => built.every((other) => other.slot !== slot)) ?? built.shift().slot };
    built.push(one);
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) steps.restart();
    change();
  }

  function change() {
    const now = built.at(-1);
    Object.assign(now, { rate: RATES[rate.value], keep: Number(keep.value) });
    keep.disabled = now.id[1] === "0";
    for (const one of built) {
      const [remember, measure, correct] = [...one.id].map((v) => v === "1");
      one.stops = walk(wasm, { narrow: NARROW, start, rate: one.rate, keepSlope: remember ? KEEP : 0, keepSquare: one.keep, measure, correct, noise: noise.value, seed, steps: STEPS });
    }
    relief.show("valley", NARROW);
    write(now);
    say(sentence(now));
    steps.setMax(STEPS, STEPS);
  }

  /** The rule as it is now. Parts that are switched off stay visible, but faint. */
  function write({ id, rate: size, keep: kept }) {
    const [remember, measure, correct] = [...id].map((v) => v === "1");
    const [k, rest] = [kept, PARTS[kept]];
    const [m, v] = [remember ? (correct ? "m′" : "m") : "g", correct ? "v′" : "v"];
    const lines = [
      [true, "g = slope here", noise.value ? "Of a random part of the data" : ""],
      [remember, "m = 0.9 · m + 0.1 · g", "Average slope: remembers the direction"],
      [measure, `v = ${k} · v + ${rest} · g²`, "Average square: measures the size"],
      [remember && correct, "m′ = m / (1 − 0.9ᵗ)", "Corrects the start, t is the number of the step"],
      [measure && correct, `v′ = v / (1 − ${k}ᵗ)`, ""],
      [true, `x = x − ${size} · ${m}${measure ? ` / √${v}` : ""}`, "The step"],
    ];
    rule.replaceChildren();
    algorithm(rule, lines.map(([, text, about]) => [0, text, about]));
    [...rule.querySelectorAll("li")].forEach((line, i) => line.classList.toggle("off", !lines[i][0]));
  }

  function sentence({ id, rate: size, keep: kept, stops }) {
    const limit = 2 / NARROW;
    if (stops.length <= STEPS) return id === "000" ? `The step size is above ${limit}. On the steep sides, each step jumps farther than the last one, and the dot flies away.` : "This step size is too large, and the dot flies away.";
    const first = (id[0] === "1" ? 1 - KEEP : 1) / Math.sqrt(1 - kept);
    const wrong = first < 0.95 || first > 1.05 ? `the first step is ${times(first)} as long as the step size` : "the first step has the right length by chance, and the next ones are too long";
    return {
      "000": `Plain gradient descent: the slope times the step size. The steep sides allow at most ${limit}, and that is little for the long way. Switch on the first part.`,
      "100": "This is momentum. Slopes across the valley change their sign and cancel out in the average. Slopes along it stay. So it can take larger steps than the slope alone, but it swings.",
      "101": "Momentum with a corrected start has no name of its own. Without the correction, the average is only a tenth of the slope in the first step.",
      "010": `This is RMSprop. Both directions go by about the step size, however steep they are. ${kept === 0.9 ? "But √v shrinks together with the slope, so it never gets calm at the goal." : `With this long memory for the size, ${wrong}.`}`,
      "011": "RMSprop with a corrected start: the first step is exactly one step size long in both directions.",
      "110": `Only the correction is missing now, and ${wrong}. Switch it on to get Adam.`,
      "111": `This is Adam: a direction from many slopes, divided by their usual size, and right from the first step.${kept === 0.999 ? "" : " Its inventors let 99.9% of the size stay."}`,
    }[id];
  }

  function show() {
    view.dirty = true;
    const at = steps.step;
    const height = ({ stops }) => (at < stops.length ? stops[at].height : NaN);
    body.replaceChildren(...built.map((one) => h("tr", { "aria-current": one === built.at(-1) },
      h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${one.slot})` }), NAMES[one.id]),
      h("td", {}, String(one.rate)),
      h("td", { "data-value": `height-${one.id}` }, Number.isNaN(height(one)) ? "flew away" : small(height(one))))));
    chart.update({
      marker: at,
      series: built.map((one) => ({ name: NAMES[one.id], color: one.slot, points: one.stops.map(({ height: v }, i) => [i, v]) })),
    });
  }

  const small = (v) => (v < 1e-4 ? "below 0.0001" : v.toPrecision(2).includes("e") ? String(Math.round(v)) : String(Number(v.toPrecision(2))));

  function draw() {
    view.clear();
    relief.draw();
    drawGoal(view);
    built.forEach(({ stops, slot }, i) => {
      const inside = stops.findIndex(({ place: [x, y] }) => Math.abs(x) > 20 || Math.abs(y) > 20);
      const now = i === built.length - 1;
      drawWay(view, inside < 0 ? stops : stops.slice(0, Math.max(1, inside)), steps.step, colorOf(slot), { lift: 1 + 5 * i, width: now ? 3 : 2, dots: now ? 30 : 0 });
    });
    view.dot([...start, 0], 7, colors.ink, { lift: 40 });
    view.flush();
  }

  draggable(view, () => [{
    at: [...start, 0],
    move: (to) => {
      start = relief.inside(to);
      change();
    },
  }]);
  build();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
