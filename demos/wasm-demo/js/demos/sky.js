// A sky for any height of the sun. A coarse picture comes at once, and a fine one a few rows at a time.

import { Pixels } from "../pixels.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { View } from "../view.js";

const [COARSE, FINE] = [128, 768];
const [WIDTH, HEIGHT] = [512, 288];
/** Milliseconds per picture for painting. */
const TIME = 9;
/** Height of the sun, haze and clouds. */
const TIMES = {
  day: ["Noon", 50, 6, 30],
  golden: ["Evening", 5, 11, 34],
  dusk: ["Dusk", -5, 6, 30],
  dust: ["Dusty air", 14, 60, 0],
  clear: ["No haze", 25, 0, 0],
};

export function mount(root, { SkyLab, sunColor }) {
  const time = choice(root, "Time", Object.entries(TIMES).map(([id, [name]]) => [id, name]), "golden", (id) => pick(id));
  const canvas = stage(root, "The sky toward the sun, above a plain with hills.");
  const say = caption(root);
  const row = controls(root);
  const sun = row.slider("Height of the sun", { min: -12, max: 70, value: 5, format: (v) => `${v}°` }, () => change());
  const haze = row.slider("Haze", { min: 0, max: 80, value: 11, format: (v) => `${(v / 1000).toFixed(3)} per km` }, () => change());
  const cover = row.slider("Clouds", { min: 0, max: 80, value: 34, format: (v) => `${v} %` }, () => change());
  const wide = row.slider("Width of the view", { min: 40, max: 130, value: 95, format: (v) => `${v}°` }, () => show());
  const out = readouts(root, { red: "Red that arrives", green: "Green", blue: "Blue" });
  const view = new View(canvas, { flat: true });
  const image = new Pixels(WIDTH, HEIGHT);
  let lab = null;
  let fine = false;
  let changed = true;
  let drawn = false;

  function pick(id) {
    [, sun.value, haze.value, cover.value] = TIMES[id];
    change();
  }

  function change() {
    changed = true;
    const colors = sunColor(sun.value, haze.value / 1000).map((v) => Math.round(100 * v));
    out.set({ red: `${colors[0]} %`, green: `${colors[1]} %`, blue: `${colors[2]} %` });
    say(sun.value < -1
      ? "The sun is gone, but it still shines on the air high above. Ozone up there takes the orange part of its light, so the sky stays blue."
      : sun.value < 12
        ? "The light takes a long way through the air. Blue was scattered away before it arrives, and orange is left."
        : haze.value > 35
          ? "Dust is larger than the waves of light. It scatters all colors alike and mostly forward, so the sky gets white around the sun."
          : "The air scatters blue much more than red. So blue comes from all directions, and red comes straight from the sun.");
  }

  function show() {
    image.rgba(lab.view(WIDTH, HEIGHT, wide.value, 0.3));
    drawn = false;
  }

  function work() {
    if (changed) {
      changed = fine = false;
      lab?.free();
      lab = new SkyLab(sun.value, haze.value / 1000, cover.value / 100, COARSE);
      lab.paint(COARSE);
      show();
      lab.restart(FINE);
      return;
    }
    const start = performance.now();
    while (!fine && performance.now() - start < TIME) {
      fine = lab.paint(1);
      if (fine) show();
    }
  }

  change();
  return {
    redraw: () => (drawn = false),
    frame() {
      work();
      if (!drawn || view.dirty) {
        view.dirty = false;
        drawn = true;
        view.clear();
        image.fit(view, { smooth: true });
      }
      root.dataset.sharp = String(fine);
    },
  };
}
