// A guitar string in slow motion, and the tones that are in it.

import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { barChart } from "../chart.js";
import { strokePath } from "../fields.js";

/** The A string of a guitar: 110 swings per second, 65 cm long. */
const TONE = 110;
const LENGTH = 65;
const TONES = 9;
/** Steps per second on the screen. The string needs 240 steps for one swing. */
const PACE = 110;
const HIGHEST = 22;

export function mount(root, { StringModel }) {
  const kind = choice(root, "Start", [["pluck", "Pluck it"], ...[1, 2, 3, 4, 5].map((n) => [`${n}`, `Tone ${n}`])], "pluck", () => start());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A string between two fixed ends", "low");
  const side = h("div");
  split.append(side);
  const bars = barChart(side, { title: "Strength of each tone", format: (v) => `${v < 0.05 ? 0 : digits(v, 2)}%` });
  legend(root, [["s1", "The string"], ["muted", "Its lowest tones, one by one"], ["s2", "Points that never move"]]);
  const numbers = readouts(root, { tone: "Lowest tone", length: "Its wavelength", speed: "Speed of a wave on the string", slow: "Slow motion" });
  const say = caption(root);
  const bar = controls(root);
  const place = bar.slider("Place of the finger", { min: 5, max: 60, step: 5, value: 20, format: (x) => `${x} of 120` }, () => {
    kind.value = "pluck";
    start();
  });
  const parts = bar.toggle("Show the tones in the string", true, () => (dirty = true));
  bar.button("Again", () => start());

  const view = new View(canvas, { flat: true, fit: [63, 26] });
  let string = null;
  let height = HIGHEST;
  let wait = 0;
  let held = 0;
  let dirty = true;

  function start() {
    string?.free();
    const mode = kind.value === "pluck" ? 0 : Number(kind.value);
    string = mode ? StringModel.mode(mode, HIGHEST) : StringModel.pluck(place.value / 120, height);
    const amounts = [...string.modes(TONES)].map(Math.abs);
    const most = Math.max(...amounts);
    bars.update(amounts.map((a, i) => ({ name: `${(i + 1) * TONE} Hz`, value: (100 * a) / most, color: "s1", active: a > 0.001 * most })));
    const lowest = mode || 1;
    numbers.set({
      tone: `${lowest * TONE} Hz`, length: `${digits((2 * LENGTH) / lowest)} cm`,
      speed: `${digits((2 * LENGTH * TONE) / 100)} m/s`, slow: `${Math.round((string.period / PACE) * TONE)} times`,
    });
    const missing = amounts.flatMap((a, i) => (a < 0.001 * most ? [i + 1] : []));
    say(mode
      ? `This is one pure tone. The string swings in ${mode} ${mode === 1 ? "part" : "parts"}, and ${mode === 1 ? "only the ends stand still" : `${mode - 1} ${mode === 2 ? "point" : "points"} between the ends never move${mode === 2 ? "s" : ""}`}. The wave seems to stand.`
      : missing.length
        ? `${missing.length > 1 ? `Tones ${missing.slice(0, -1).join(", ")} and ${missing.at(-1)} are` : `Tone ${missing[0]} is`} not in the string, because the finger is at a point that never moves in ${missing.length > 1 ? "these tones" : "this tone"}.`
        : "Two corners run apart, turn around at the ends and meet again. Pull the string at another place, and the strengths of the tones change.");
    wait = 0;
    dirty = true;
  }

  draggable(view, () => [{
    at: [place.value - 60, 0, 0], reach: 1e4, move: ([x, y]) => {
      // Both halves of the string are alike, and the slider only has one of them.
      const spot = Math.round(Math.max(5, Math.min(115, x + 60)));
      kind.value = "pluck";
      height = Math.abs(y) < 1 ? 1 : Math.max(-HIGHEST, Math.min(HIGHEST, y));
      place.value = Math.min(spot, 120 - spot);
      start();
      if (spot > 60) {
        string.free();
        string = StringModel.pluck(spot / 120, height);
      }
      held = 0.05;
    },
  }]);

  function draw() {
    const at = (heights) => Array.from(heights, (y, i) => [i - 60, y, 0]);
    const mode = kind.value === "pluck" ? 0 : Number(kind.value);
    view.clear();
    view.line([-60, 0, 0], [60, 0, 0], colors.line, 1, { lift: -5 });
    if (parts.checked && !mode) {
      string.modes(4).forEach((amount, i) => {
        const sine = Array.from({ length: 121 }, (_, k) => [k - 60, amount * Math.sin((Math.PI * (i + 1) * k) / 120), 0]);
        strokePath(view, sine, fade(colors.muted, 0.75 - 0.13 * i), 1.5, { lift: -2 });
      });
    }
    strokePath(view, at(string.heights()), colors.s1, 3.5, { lift: 1 });
    for (let i = 0; i <= (mode || 1); i++) view.dot([(120 * i) / (mode || 1) - 60, 0, 0], 5, colors.s2, { lift: 3 });
    if (view.busy) view.dot([place.value - 60, 0, 0], 3, colors.muted, { lift: 2 });
    view.flush();
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      held = view.busy ? 0.05 : held - dt;
      if (held <= 0) {
        wait = Math.min(20, wait + dt * PACE);
        const steps = Math.floor(wait);
        wait -= steps;
        string.advance(steps);
        dirty ||= steps > 0;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
