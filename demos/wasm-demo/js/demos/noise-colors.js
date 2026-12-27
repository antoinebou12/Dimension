// Noise in five colors: the wave, its spectrum, and the sound.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { play } from "../speaker.js";

const RATE = 48_000;
const SECONDS = 3;
/** Samples in the picture of the wave: 20 milliseconds. */
const SHOWN = 960;
/** How many samples the picture moves on per second. */
const SPEED = 500;
const [LOW, HIGH] = [20, 20_000];
/** The power per band of white noise with the size 1, for a spectrum of 8192 samples. */
const LEVEL = 10 * Math.log10(1 / 4096);
const NAMES = {
  brown: ["Brown", "Deep, like a waterfall far away. Each value is the one before plus a random number, so the wave wanders slowly.", "#a2682f"],
  pink: ["Pink", "Like steady rain. Every octave has the same power, from the deepest to the highest. Many things in nature change like this.", "#e0689c"],
  white: ["White", "Like an old radio between two stations. Every value is a new random number, and all frequencies are equally strong.", null],
  blue: ["Blue", "Mostly high tones. The difference between neighbors in pink noise.", "#2f7de1"],
  violet: ["Violet", "Only a sharp hiss is left. The difference between neighbors in white noise.", "#8b5cf6"],
};

export function mount(root, { coloredNoise, noiseBands, noiseSlope }) {
  const kind = choice(root, "Color", Object.entries(NAMES).map(([id, [name]]) => [id, name]), "pink", () => pick());
  const wave = new View(stage(root, "The wave of the noise over 20 milliseconds", "small"), { flat: true });
  const view = new View(stage(root, "How strong each frequency is, for all five colors", "low"), { flat: true });
  view.canvas.style.marginTop = "0.6rem";
  const say = caption(root);
  const row = controls(root);
  row.button("Listen", () => play(sounds[kind.value], RATE));
  row.button("Another one", () => {
    seed += 1;
    load();
  });
  const out = readouts(root, { slope: "Measured change per octave", times: "Twice the frequency has" });
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let seed = 1;
  let place = 0;
  let sounds = {};
  let lines = {};
  let dirty = true;

  const colorOf = (id) => NAMES[id][2] ?? colors["ink-2"];

  function load() {
    for (const id of Object.keys(NAMES)) {
      sounds[id] = coloredNoise(id, SECONDS * RATE, seed);
      const flat = noiseBands(sounds[id], LOW / RATE, HIGH / RATE);
      lines[id] = Array.from({ length: flat.length / 2 }, (_, i) => [RATE * flat[2 * i], flat[2 * i + 1] - LEVEL]);
    }
    pick();
  }

  function pick() {
    const slope = noiseSlope(sounds[kind.value]);
    const text = Math.abs(slope).toFixed(1);
    const sign = text === "0.0" ? "" : slope < 0 ? "−" : "+";
    const times = 10 ** (slope / 10);
    out.set({ slope: `${sign}${text} dB`, times: `${times < 0.95 ? times.toFixed(2) : times.toFixed(1)} × the power` });
    say(NAMES[kind.value][1]);
    dirty = true;
  }

  function drawWave() {
    wave.clear();
    const samples = sounds[kind.value];
    const start = Math.floor(place) % (samples.length - SHOWN - 1);
    const plot = new Plot(wave, { x: [0, 20], y: [-4, 4], box: [22, 8, -22, -30] });
    plot.axes({ ys: [], formatX: (v) => `${v} ms` });
    plot.stroke([[plot.left, plot.py(0)], [plot.right, plot.py(0)]], colors.line, 1);
    plot.clip(() => plot.line(Array.from({ length: SHOWN + 1 }, (_, i) => [(20 * i) / SHOWN, samples[start + i]]), colorOf(kind.value), 1.4));
  }

  function drawSpectrum() {
    view.clear();
    const narrow = view.width < 500;
    const plot = new Plot(view, { x: [LOW, HIGH], y: [-60, 34], box: [48, 24, narrow ? -14 : -70, -38], log: true });
    plot.axes({
      xs: narrow ? [20, 200, 2000, 20000] : [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000],
      ys: [-60, -40, -20, 0, 20], formatX: (v) => (v >= 1000 ? `${v / 1000}k` : v), formatY: (v) => String(v).replace("-", "−"),
      x: "Frequency in hertz", y: "Power per hertz in decibels, white noise is 0",
    });
    plot.clip(() => {
      for (const [id, points] of Object.entries(lines)) if (id !== kind.value) plot.line(points, fade(id === "white" ? colors["ink-2"] : colorOf(id), 0.35), 1.5);
      plot.line(lines[kind.value], colorOf(kind.value), 3);
    });
    if (narrow) return;
    // The names next to the ends of the lines, from the top to the bottom and never on top of each other.
    const ends = Object.entries(lines).map(([id, points]) => ({ id, y: plot.py(points.at(-1)[1]) })).sort((a, b) => a.y - b.y);
    const middle = ends.findIndex(({ id }) => id === "white");
    for (let i = middle - 1; i >= 0; i--) ends[i].y = Math.min(ends[i].y, ends[i + 1].y - 15);
    for (let i = middle + 1; i < ends.length; i++) ends[i].y = Math.max(ends[i].y, ends[i - 1].y + 15);
    for (const { id, y } of ends) plot.label(plot.right + 8, y + 4, NAMES[id][0], { light: id !== kind.value, color: colorOf(id) });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!still) place += SPEED * dt;
      if (!still || dirty || wave.dirty) drawWave();
      if (dirty || view.dirty) drawSpectrum();
      dirty = wave.dirty = view.dirty = false;
    },
  };
}
