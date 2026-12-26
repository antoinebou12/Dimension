// A sine wave and its samples: false slow waves above half of the rate, and rounding noise.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { play } from "../speaker.js";

const RATE = 8000;
const COUNT = 17; // samples in the picture, for 2 ms
const FINE = 60; // points of the drawn curves between two samples
const HIGHEST = 12_000;
const hertz = (f) => `${Math.round(f).toLocaleString("en-US")} Hz`;

export function mount(root, wasm) {
  const view = new View(stage(root, "A sine wave over two milliseconds, its samples as dots, and the slowest wave through the same dots", "low"), { flat: true });
  legend(root, [["s1", "The real wave"], ["ink", "The samples"], ["s2", "The wave that you hear"]]);
  const say = caption(root);
  const bar = controls(root);
  const tone = bar.slider("Tone", { min: 100, max: HIGHEST, step: 50, value: 800, format: hertz }, () => rise(false));
  const bits = bar.slider("Bits for each sample", { min: 1, max: 16, value: 4 }, () => (dirty = true));
  const run = bar.button("Stop the tone", () => rise(!rising));
  bar.button("Listen", () => play(wasm.filtersRound(wasm.filtersSine(tone.value, RATE, RATE), bits.value), RATE));
  bar.button("Listen to a rising tone", () => play(wasm.filtersRound(wasm.filtersRising(200, 7800, RATE, 4 * RATE), bits.value), RATE));

  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const noise = new View(stage(left, "Distance between signal and noise for 1 to 16 bits, measured and from the rule", "low"), { flat: true });
  const numbers = readouts(right, { real: "Tone", heard: "What you hear", steps: "Steps", measured: "Signal to noise, measured", rule: "The rule 6.02 b + 1.76" });
  const measured = Array.from({ length: 16 }, (_, i) => wasm.filtersNoise(i + 1));

  let rising = false;
  let exact = 0;
  let dirty = true;

  function rise(on) {
    rising = on;
    exact = tone.value;
    run.textContent = on ? "Stop the tone" : "Let the tone rise";
    dirty = true;
  }
  rise(!matchMedia("(prefers-reduced-motion: reduce)").matches);

  function draw() {
    const frequency = tone.value;
    const heard = wasm.filtersAlias(frequency, RATE);
    view.clear();
    const most = COUNT - 1;
    const plot = new Plot(view, { x: [0, (1000 * most) / RATE], y: [-1.15, 1.15], box: [34, 14, -14, -36] });
    const levels = 2 ** bits.value;
    if (bits.value <= 5) {
      for (let i = 0; i < levels; i++) {
        const y = (2 * i + 1) / levels - 1;
        plot.line([[plot.x[0], y], [plot.x[1], y]], colors.line, 1);
      }
    }
    plot.axes({ ys: [-1, 0, 1], x: "Milliseconds", grid: false });
    const curve = (f) => Array.from(wasm.filtersSine(f, RATE * FINE, most * FINE + 1), (y, i) => [(1000 * i) / (RATE * FINE), y]);
    plot.line(curve(frequency), fade(colors.s1, 0.8), 2);
    if (Math.abs(heard - frequency) > 1e-6) plot.line(curve(heard), colors.s2, 3);
    const samples = wasm.filtersRound(wasm.filtersSine(frequency, RATE, COUNT), bits.value);
    samples.forEach((y, i) => {
      const x = (1000 * i) / RATE;
      plot.line([[x, 0], [x, y]], fade(colors.ink, 0.35), 1.5);
      plot.dot([x, y], 5, colors.ink);
    });

    noise.clear();
    const rule = (b) => 6.02 * b + 1.76;
    const chart = new Plot(noise, { x: [0.5, 16.5], y: [0, 105], box: [40, 24, -14, -36] });
    chart.axes({ xs: [1, 4, 8, 12, 16], ys: [0, 25, 50, 75, 100], x: "Bits", y: "Decibels" });
    chart.line([[1, rule(1)], [16, rule(16)]], colors.muted, 1.5, [6, 5]);
    measured.forEach((v, i) => {
      const chosen = i + 1 === bits.value;
      chart.dot([i + 1, v], chosen ? 7 : 3.5, chosen ? colors.s1 : fade(colors.s1, 0.6));
    });

    if (frequency < RATE / 2) say(`Below ${hertz(RATE / 2)}, each wave has more than two samples. No other tone below this limit goes through the same dots.`);
    else if (frequency === RATE / 2) say("Exactly two samples for each wave. Here they hit the zeros, and the tone is lost.");
    else if (Math.abs(heard) < 1) say("Each sample hits the same point of the wave, so there is nothing to hear.");
    else say(`Above ${hertz(RATE / 2)}, a slower wave goes through the same dots. You hear ${hertz(Math.abs(heard))} instead of ${hertz(frequency)}.`);
    numbers.set({
      real: hertz(frequency),
      heard: hertz(Math.abs(heard)),
      steps: levels.toLocaleString("en-US"),
      measured: `${measured[bits.value - 1].toFixed(1)} dB`,
      rule: `${rule(bits.value).toFixed(1)} dB`,
    });
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (rising) {
        exact += 700 * dt;
        if (exact > HIGHEST) exact = 100;
        const next = 50 * Math.round(exact / 50);
        if (next !== tone.value) {
          tone.value = next;
          dirty = true;
        }
      }
      if (dirty || view.dirty || noise.dirty) draw();
      dirty = view.dirty = noise.dirty = false;
    },
  };
}
