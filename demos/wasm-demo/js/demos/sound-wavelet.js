// A noisy sound, cleaned with wavelets and with a low-pass filter, to see and to hear.

import { iconButton } from "../icons.js";
import { write } from "../language.js";
import { Plot } from "../plot.js";
import { play } from "../speaker.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, mix } from "../view.js";

const POWER = 15;
/** Good numbers of levels. Low tones should stay in the rough part. */
const LEVELS = { clicks: 6, melody: 3, both: 3, crackles: 2 };
const NAMES = { clean: "Without noise", noisy: "With noise", wavelets: "Wavelets", filter: "Low-pass filter" };
const TONES = { clean: "muted", noisy: "s2", wavelets: "s1", filter: "s3" };
const decibels = (x) => (Number.isFinite(x) ? `${x.toFixed(1).replace("-", "−")} dB` : "–");

export function mount(root, { SoundCleaner, soundScalogram }) {
  const sound = choice(root, "Sound", [["clicks", "Clicks"], ["melody", "Melody"], ["both", "Both"]], "clicks", () => load());
  const noise = choice(root, "Noise", [["hiss", "Hiss"], ["crackles", "Crackles"]], "hiss", () => load());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const canvas = stage(left, "The wave of the chosen sound, and below it its scalogram: a row for each level, with a strong color where the details are large", "tall");
  const view = new View(canvas, { flat: true });
  const zoom = new View(stage(right, "One moment of the sound, enlarged, before and after cleaning", "low"), { flat: true });
  legend(right, Object.entries(NAMES).map(([key, name]) => [TONES[key], name]));
  const shown = choice(right, "Sound in the picture", Object.entries(NAMES), "noisy", () => show());
  iconButton(controls(right), "listen", "Listen", () => play(sounds[shown.value], tool.rate));
  const say = caption(root);
  const bar = controls(root);
  const wavelet = bar.select("Wavelet", [["daubechies", "Daubechies 4"], ["haar", "Haar"]], "daubechies", () => clean());
  const shrink = bar.select("Rule", [["hard", "Hard"], ["soft", "Soft"]], "hard", () => clean());
  const levels = bar.slider("Levels", { min: 1, max: 8, value: LEVELS.clicks }, () => clean());
  const limit = bar.slider("Limit", { min: 0, max: 0.6, step: 0.005, value: 0.2, format: (v) => v.toFixed(3) }, () => ((auto.checked = false), clean()));
  const auto = bar.toggle("Find the limit", true, () => clean());
  const corner = bar.slider("Corner of the filter", { min: 200, max: 7000, step: 100, value: 1000, format: (v) => `${v} Hz` }, () => clean());
  const numbers = readouts(root, { before: "Before", after: "Wavelets", filter: "Low-pass filter", left: "Details left" });

  let tool = null;
  let sounds = {};
  let most = 1;
  let picture = [];
  let dirty = true;

  function load() {
    tool?.free();
    tool = new SoundCleaner(sound.value, noise.value, noise.value === "hiss" ? 0.05 : 0.9, POWER);
    sounds = { clean: tool.clean(), noisy: tool.noisy() };
    most = 1.05 * sounds.noisy.reduce((max, v) => Math.max(max, Math.abs(v)), 0);
    auto.checked = true;
    levels.value = LEVELS[noise.value] ?? LEVELS[sound.value];
    clean();
  }

  function clean() {
    const crackles = noise.value === "crackles";
    shrink.disabled = crackles;
    if (auto.checked) limit.value = crackles ? 0.06 : tool.limit(wavelet.value, levels.value);
    const [left, ...after] = tool.wavelets(wavelet.value, levels.value, crackles ? "peaks" : shrink.value, limit.value);
    sounds.wavelets = Float64Array.from(after);
    sounds.filter = tool.lowPass(corner.value);
    const [before, better, filtered] = ["noisy", "wavelets", "filter"].map((key) => tool.ratio(sounds[key]));
    numbers.set({ before: decibels(before), after: decibels(better), filter: decibels(filtered), left: `${digits(left)} of ${digits(sounds.clean.length - (sounds.clean.length >> levels.value))}` });
    say(crackles
      ? `A crackle is much larger than the details around it. So the rule is turned around: large details become 0. Real clicks look the same, so they get lost as well.${filtered > better ? " The filter does it a bit better here." : ""}`
      : better > filtered
        ? "The wavelets win here. A click needs few large details, and all small ones can go."
        : `The filter wins here. The low tones are below its corner, and nearly all hiss is above it.${sound.value === "both" ? " But it erases the click in the small picture." : ""}`);
    show();
  }

  function show() {
    picture = [];
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const [start, end] = [width < 480 ? 58 : 84, width - 10];
    const middle = 0.4 * height;
    const samples = sounds[shown.value];
    const seconds = samples.length / tool.rate;
    const columns = Math.max(1, Math.floor(end - start));
    c.fillStyle = colors[TONES[shown.value]];
    for (let x = 0; x < columns; x++) {
      const part = samples.subarray(Math.floor((x * samples.length) / columns), Math.ceil(((x + 1) * samples.length) / columns));
      let [low, high] = [Infinity, -Infinity];
      for (const v of part) [low, high] = [Math.min(low, v), Math.max(high, v)];
      const y = (v) => 0.5 * middle + 6 - (v / most) * 0.48 * middle;
      c.fillRect(start + x, y(high), 1, Math.max(1, y(low) - y(high)));
    }
    write(c, NAMES[shown.value], start, 16, { font: "600 13px system-ui, sans-serif" });
    const count = levels.value;
    const cells = Math.min(256, columns);
    if (!picture.length) picture = soundScalogram(samples, wavelet.value, count, cells);
    const top = middle + 24;
    const tall = (height - top - 40) / count;
    for (let level = 0; level < count; level++) {
      for (let i = 0; i < cells; i++) {
        // The square root keeps small details visible.
        c.fillStyle = mix(colors["seq-0"], colors["seq-1"], Math.min(1, Math.sqrt(picture[level * cells + i] / 1.2)));
        const x = start + (i * columns) / cells;
        c.fillRect(x, top + level * tall, columns / cells + 0.6, tall - 1.5);
      }
      const tone = tool.rate / 2 ** (level + 2);
      write(c, tone >= 1000 ? `${tone / 1000}–${tone / 500} kHz` : `${Math.round(tone)}–${Math.round(2 * tone)} Hz`, start - 6, top + (level + 0.5) * tall + 4, { align: "right", edge: false, color: colors.muted, font: `${width < 480 ? 9 : 11}px system-ui, sans-serif` });
    }
    for (let t = 0; t <= seconds + 1e-9; t += 0.5) write(c, `${t} s`, start + (t / seconds) * columns, height - 22, { align: t ? (t > seconds - 0.1 ? "right" : "center") : "left", edge: false, color: colors.muted, font: "11px system-ui, sans-serif" });
    write(c, "Scalogram: details of each level over time", start, height - 6, { edge: false, color: colors.muted, font: "11px system-ui, sans-serif" });
  }

  function drawZoom() {
    // The third click, or the same moment of the melody.
    const from = Math.floor((2 + 0.24) * (sounds.clean.length / 8)) - 40;
    const plot = new Plot(zoom, { x: [0, 10], y: [-most, most], box: [32, 10, -14, -34] });
    zoom.clear();
    plot.axes({ x: "Milliseconds" });
    plot.clip(() => ["noisy", "clean", "filter", "wavelets"].forEach((key) => {
      const points = Array.from({ length: 161 }, (_, i) => [i / 16, sounds[key][from + i]]);
      plot.line(points, colors[TONES[key]], key === "noisy" ? 1 : key === "clean" ? 4 : 2);
    }));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (view.dirty) picture = [];
      if (dirty || view.dirty) draw();
      if (dirty || zoom.dirty) drawZoom();
      dirty = view.dirty = zoom.dirty = false;
    },
  };
}
