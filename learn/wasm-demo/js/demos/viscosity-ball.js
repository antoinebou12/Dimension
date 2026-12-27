// The same ball sinks through water, olive oil and honey.

import { View, colors, fade, mix } from "../view.js";
import { box, letters } from "../flat.js";
import { controls, digits, readouts, stage } from "../ui.js";

const DEPTH = 0.1;
/** Density in kilograms per cubic meter and viscosity in pascal seconds, at about 20 °C. */
const LIQUIDS = [["Water", 1000, 0.001, "s1"], ["Olive oil", 910, 0.084, "s3"], ["Honey", 1400, 10, "s2"]];
const BALLS = { steel: ["Steel", 7800], glass: ["Glass", 2500], cork: ["Cork", 200] };

export function mount(root, { sinkingBall }) {
  const canvas = stage(root, "Three glasses with water, olive oil and honey. The same ball moves through each of them.");
  const view = new View(canvas, { flat: true });
  const entries = {};
  LIQUIDS.forEach(([name], i) => Object.assign(entries, { [`speed${i}`]: `Speed in ${name.toLowerCase()}`, [`reynolds${i}`]: "Reynolds number there" }));
  const numbers = readouts(root, entries);
  const bar = controls(root);
  const ball = bar.select("Ball", Object.entries(BALLS).map(([id, [name]]) => [id, name]), "steel", () => change());
  const size = bar.slider("Diameter", { min: 0.5, max: 10, step: 0.5, value: 4, format: (v) => `${v} mm` }, () => change());
  let [results, places] = [[], [0, 0, 0]];

  function change() {
    results = LIQUIDS.map(([, density, viscosity]) => sinkingBall(size.value / 2000, BALLS[ball.value][1], density, viscosity));
    places = [0, 0, 0];
    results.forEach(([speed, , reynolds], i) => {
      const slow = Math.abs(speed) < 0.1;
      numbers.set({
        [`speed${i}`]: `${digits((slow ? 1000 : 100) * Math.abs(speed), 3)} ${slow ? "mm" : "cm"}/s${speed < 0 ? " up" : ""}`,
        [`reynolds${i}`]: digits(reynolds, 2),
      });
    });
  }

  function draw() {
    view.clear();
    const { context: c } = view;
    const gap = Math.min(40, 0.05 * view.width);
    const wide = Math.min(150, (view.width - 4 * gap) / 3);
    const [top, bottom] = [34, view.height - 30];
    LIQUIDS.forEach(([name, , , ink], i) => {
      const left = view.width / 2 + (i - 1) * (wide + gap) - wide / 2;
      const color = colors[ink];
      box(c, left, top, wide, bottom - top, { fill: fade(color, 0.22), stroke: mix(color, colors.stage, 0.3), radius: 6 });
      letters(c, name, left + wide / 2, top - 15, { size: 13 });
      const [speed, , reynolds] = results[i];
      const r = Math.max(3, ((size.value / 2000) * (bottom - top)) / DEPTH);
      const part = speed < 0 ? 1 - places[i] : places[i];
      const y = top + r + 3 + part * (bottom - top - 2 * r - 6);
      const x = left + wide / 2;
      if (reynolds > 20 && places[i] > 0.02 && places[i] < 0.99) {
        // Behind a fast ball, the liquid swirls.
        c.strokeStyle = fade(color, 0.8);
        c.lineWidth = 1.5;
        const back = speed < 0 ? 1 : -1;
        for (const side of [-1, 1]) {
          c.beginPath();
          c.arc(x + side * 0.6 * r, y + back * 1.8 * r, 0.55 * r + 2, 0, 5);
          c.stroke();
        }
      }
      c.beginPath();
      c.arc(x, y, r, 0, 7);
      c.fillStyle = ball.value === "cork" ? mix(colors.s2, colors.ink, 0.35) : mix(colors.shape, colors.ink, 0.45);
      c.fill();
      const time = DEPTH / Math.abs(speed);
      const text = time > 90 ? `${digits(time / 60, 2)} min` : `${digits(time, 2)} s`;
      letters(c, `10 cm in ${text}`, left + wide / 2, bottom + 15, { color: colors.muted, size: 12, weight: 400 });
    });
  }

  change();
  return {
    redraw: draw,
    frame(dt) {
      const step = Math.min(dt, 0.05);
      results.forEach(([speed], i) => {
        // A short rest at the end, and then once more.
        places[i] += (step * Math.abs(speed)) / DEPTH;
        if (places[i] > 1 + Math.abs(speed) / DEPTH) places[i] = 0;
      });
      const shown = places.slice();
      places = shown.map((p) => Math.min(p, 1));
      draw();
      places = shown;
      view.dirty = false;
    },
  };
}
