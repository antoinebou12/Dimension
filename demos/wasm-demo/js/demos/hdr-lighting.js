// A sky at any exposure, and how much of its light a screen can show.

import { barChart } from "../chart.js";
import { Pixels } from "../pixels.js";
import { dropZone, skies } from "../skies.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";
import { View, colors } from "../view.js";

const [WIDTH, HEIGHT] = [768, 384];
/** Stops of the chart. Stop 0 ends at the white of the screen. */
const [FIRST, BARS] = [-8, 24];

const times = (stops) => (stops === 0 ? "as it is" : `${2 ** Math.abs(stops)} × ${stops < 0 ? "darker" : "brighter"}`);

export function mount(root, wasm) {
  let now = null;
  let dirty = true;
  let shares = [];

  const show = skies(root, wasm, (next) => {
    now = next;
    shares = Array.from(now.sky.lightByStop(FIRST, BARS));
    dirty = true;
  });
  const canvas = stage(root, "The sky in all directions as a flat picture. The horizon is in the middle.", "sky-map");
  const view = new View(canvas, { flat: true });
  const image = new Pixels(WIDTH, HEIGHT);
  const say = caption(root);
  const row = controls(root);
  const exposure = row.slider("Exposure", { min: -16, max: 6, value: 0, format: times }, () => (dirty = true));
  dropZone(root, wasm);
  const out = readouts(root, {
    peak: "Brightest point",
    cut: "Light from pixels above white",
    sun: "Sun's part on a surface that faces it",
  });
  const chart = barChart(root, { title: "Where the light is, from dark to bright pixels", format: (v) => `${digits(100 * v, 2)} %` });

  function draw() {
    image.rgba(now.sky.picture(WIDTH, HEIGHT, exposure.value));
    view.clear();
    const { x, y, scale } = image.fit(view, { smooth: true });
    const [u, v, part] = now.sky.sun();
    if (part !== undefined) {
      const c = view.context;
      c.beginPath();
      c.arc(x + u * WIDTH * scale, y + v * HEIGHT * scale, 14, 0, 7);
      c.strokeStyle = colors.s2;
      c.lineWidth = 2;
      c.stroke();
    }

    // A pixel is cut off if it is brighter than white at this exposure.
    const above = shares.filter((_, i) => FIRST + i >= -exposure.value).reduce((a, b) => a + b, 0);
    const { peak } = now.sky;
    out.set({
      peak: `${digits(peak, 3)} × white`,
      cut: `${digits(100 * above, 2)} %`,
      sun: part === undefined ? "no sun" : `${digits(100 * part, 2)} %`,
    });
    const last = shares.findLastIndex((v) => v > 0);
    const start = Math.max(0, shares.findIndex((v) => v > 0.001));
    chart.update(shares.slice(start, last + 1).map((value, i) => {
      const stop = FIRST + start + i;
      return { name: stop < 0 ? `1/${2 ** -stop} of white` : `${2 ** stop} × white`, value, color: stop >= -exposure.value ? "s2" : "s1" };
    }));
    const needed = Math.ceil(Math.log2(Math.max(peak, 1e-6)));
    say(needed <= 0
      ? "Nothing in this picture is brighter than white, so a screen can show all of it."
      : exposure.value > -needed
        ? `Everything that is brighter than white looks the same. Only at ${times(-needed)}, the brightest point is no longer cut off.`
        : "Now nothing is cut off. Only the brightest things are left, and they give a large part of the light.");
    dirty = false;
  }

  show();
  return {
    redraw: draw,
    frame() {
      if (dirty || view.dirty) {
        view.dirty = false;
        draw();
      }
    },
  };
}
