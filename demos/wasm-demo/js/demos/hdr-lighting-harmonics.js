// The soft light of a whole sky in nine numbers: the exact ball, the cheap one, and the difference.

import { letters } from "../flat.js";
import { Pixels, divergingTable } from "../pixels.js";
import { skies } from "../skies.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";
import { View } from "../view.js";

const SIDE = 96;
const SMALL = 48;
/** Differences of this size get the full color. */
const FULL = 0.3;
const NUMBERS = [1, 4, 9];

/** Cuts a ball out of its square picture. */
function drawBall(c, image, x, y, size) {
  c.save();
  c.beginPath();
  c.arc(x, y, size / 2, 0, 7);
  c.clip();
  image.draw(c, x - size / 2, y - size / 2, size, size, { smooth: true });
  c.restore();
}

export function mount(root, wasm) {
  let now = null;
  let dirty = true;

  const show = skies(root, wasm, (next) => {
    now = next;
    dirty = true;
  });
  const balls = new View(stage(root, "Three balls: exact light, light from the bands, and the difference.", "sky-balls"), { flat: true });
  const functions = new View(stage(root, "The nine basis functions on small balls, in rows of 1, 3 and 5.", "sky-functions"), { flat: true });
  const row = controls(root);
  const bands = row.slider("Bands", { min: 1, max: 3, value: 3, format: (v) => `${v} (${NUMBERS[v - 1]} ${v === 1 ? "number" : "numbers"} per color)` }, () => (dirty = true));
  const out = readouts(root, { mean: "Mean error", most: "Largest error", numbers: "Numbers instead of pixels" });
  const say = caption(root);

  const images = Array.from({ length: 3 }, () => new Pixels(SIDE, SIDE));
  const basis = Array.from({ length: 9 }, () => new Pixels(SMALL, SMALL));

  function draw() {
    const { sky } = now;
    images[0].rgba(sky.matteBall(SIDE, 0));
    images[1].rgba(sky.matteBall(SIDE, bands.value));
    const color = divergingTable();
    const gaps = sky.matteDifference(SIDE, bands.value);
    images[2].paint((i) => color(gaps[i] / FULL));

    balls.clear();
    const size = Math.min(balls.width / 3 - 16, balls.height - 34);
    ["Exact", `From ${NUMBERS[bands.value - 1]} × 3 numbers`, "Difference"].forEach((name, i) => {
      const middle = (balls.width * (i + 0.5)) / 3;
      drawBall(balls.context, images[i], middle, size / 2 + 6, size);
      letters(balls.context, name, middle, size + 20, { size: 13 });
    });

    functions.clear();
    const weights = Array.from(sky.weights());
    const cell = Math.min(functions.width / 9, 74);
    for (let k = 0; k < 9; k++) {
      const band = Math.floor(Math.sqrt(k));
      const values = wasm.HdrSky.harmonic(k, SMALL);
      basis[k].paint((i) => color(values[i]));
      const c = functions.context;
      c.globalAlpha = band < bands.value ? 1 : 0.18;
      const x = functions.width / 2 + (k - 4) * cell;
      drawBall(c, basis[k], x, 0.42 * cell + 6, 0.84 * cell);
      letters(c, digits(weights[k], 2).replace("-", "−"), x, 0.84 * cell + 20, { size: cell > 50 ? 12 : 10 });
      c.globalAlpha = 1;
    }

    const [mean, most] = sky.matteError(SIDE, bands.value);
    out.set({
      mean: `${digits(100 * mean, 2)} %`,
      most: `${digits(100 * most, 2)} %`,
      numbers: `${3 * NUMBERS[bands.value - 1]} instead of ${(3 * sky.size[0] * sky.size[1]).toLocaleString("en")}`,
    });
    say([
      "One number per color is only the mean light, so the ball looks flat.",
      "Three more numbers say from where most of the light comes.",
      mean < 0.04
        ? "Nine numbers are nearly the same as the whole sky."
        : "Nine numbers get close. Small bright things like the sun are the most difficult case, so games add the sun as a lamp of its own.",
    ][bands.value - 1]);
    dirty = false;
  }

  show();
  return {
    redraw: draw,
    frame() {
      if (dirty || balls.dirty || functions.dirty) {
        balls.dirty = functions.dirty = false;
        draw();
      }
    },
  };
}
