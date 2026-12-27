// Clouds that push the places of other clouds.

import { Pixels } from "../pixels.js";
import { caption, choice, controls, digits, readouts } from "../ui.js";
import { sheet } from "../flat.js";

const [WIDTH, HEIGHT] = [320, 160];
const TEXTS = {
  0: "Plain clouds: four layers of noise. Each pixel looks up its own place.",
  1: "One round: two other clouds say how far each pixel looks to the side. The clouds get pulled into streaks.",
  2: "Two rounds: the clouds that push get pushed themselves. Now it looks like marble or like the storms of Jupiter.",
};

export function mount(root, { PixelShader, warpShader }) {
  let [dirty, shader, pixels, time, cost, wait] = [true, null, null, 0, 0, 0];
  const rounds = choice(root, "Rounds", [["0", "Plain clouds"], ["1", "Pushed once"], ["2", "Pushed twice"]], "2", () => load());
  const view = sheet(root, "Clouds that are bent by other clouds", "photo");
  view.canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
  view.canvas.style.height = "auto";
  const say = caption(root);
  const numbers = readouts(root, { work: "Operations for each pixel", ms: "Time in Rust" });
  const bar = controls(root);
  const strength = bar.slider("How far they push", { min: 0, max: 6, step: 0.25, value: 3, format: (v) => v.toFixed(2) }, () => load());
  const moves = bar.toggle("Let the time run", false, () => load());

  function load() {
    shader?.free();
    // A moving picture has a quarter of the pixels, so that it comes four times as often.
    const [width, height] = [WIDTH, HEIGHT].map((x) => (moves.checked ? x / 2 : x));
    shader = new PixelShader(warpShader(Number(rounds.value), strength.value), width, height);
    pixels = new Pixels(width, height);
    say(TEXTS[rounds.value]);
    dirty = true;
  }

  function paint() {
    const start = performance.now();
    shader.set(time, 0, 0);
    pixels.rgba(shader.paint());
    cost = (performance.now() - start) / 1000;
    numbers.set({ work: shader.work, ms: `${digits(1000 * cost, 2)} ms` });
  }

  load();
  return {
    frame(dt) {
      if (moves.checked) time += Math.min(dt, 0.1);
      wait += dt;
      // A slow picture comes less often, so that the page stays quick.
      if (dirty || (moves.checked && 0.4 * wait >= cost)) {
        paint();
        wait = 0;
        view.dirty = true;
      }
      if (view.dirty) {
        view.clear();
        pixels.draw(view.context, 0, 0, view.width, view.height, { smooth: true });
      }
      dirty = view.dirty = false;
    },
    redraw: () => (view.dirty = true),
  };
}
