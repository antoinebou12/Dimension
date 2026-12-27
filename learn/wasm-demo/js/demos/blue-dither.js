// A picture with two colors only, and the tile of limits that decides about each pixel.

import { View, colors } from "../view.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const WAYS = {
  half: ["Half", "Everything brighter than half is white. All the details in the sky and the water are gone."],
  chance: ["By chance", "Each pixel gets a random limit. The shades are right on average, but the picture looks like sand."],
  grid: ["Regular grid", "The limits repeat every 8 pixels in a fixed order. This is quick and even, but you see crosses and squares."],
  blue: ["Blue noise", "The limits come from the tile. The dots are spread evenly and there is no pattern."],
  handing: ["Hand on the error", "A pixel that is too bright makes its neighbors a little darker. This looks best here, but each pixel has to wait for the ones before it."],
};
/** Pixels of the page for each pixel of the picture. */
const COARSE = 2;
const BLOCK = 8;

export function mount(root, { BlueDither }) {
  const way = choice(root, "How to draw", Object.entries(WAYS).map(([id, [name]]) => [id, name]), "blue", () => change());
  const side = h("div", { class: "main-side" });
  root.append(side);
  const [left, right] = [h("div"), h("div")];
  side.append(left, right);
  const view = new View(stage(left, "The original picture on the left, and the same picture with black and white pixels on the right", "photo"), { flat: true });
  const say = caption(right);
  const out = readouts(right, { error: `Off by, in blocks of ${BLOCK} × ${BLOCK}` });
  right.append(h("h3", {}, "The tile with the limits, four times"));
  const tile = new View(stage(right, "Four copies of a square tile with gray pixels. There is no seam between them.", "low"), { flat: true });
  const row = controls(root);
  const original = row.slider("Original on the left", { min: 0, max: 100, value: 30, format: (v) => `${v} %` }, () => (view.dirty = true));
  const picture = row.select("Picture", [["lighthouse", "Lighthouse"], ["ramp", "From black to white"]], "lighthouse", () => load());
  let dither = null;
  let pixels = null;
  let shades = null;
  let limits = null;

  function load() {
    const [width, height] = [view.width, view.height].map((v) => Math.max(8, Math.ceil(v / COARSE)));
    dither?.free();
    dither = new BlueDither(picture.value, width, height);
    pixels = new Pixels(width, height);
    shades = new Pixels(width, height).gray(dither.shades());
    limits ??= new Pixels(64, 64).gray(dither.tile());
    change();
  }

  function change() {
    pixels.gray(dither.dither(way.value).map((white) => 255 * white));
    out.set({ error: `${(100 * dither.error(BLOCK)).toFixed(1)} %` });
    say(WAYS[way.value][1]);
    view.dirty = true;
  }

  function draw() {
    if (pixels.width !== Math.max(8, Math.ceil(view.width / COARSE)) || pixels.height !== Math.max(8, Math.ceil(view.height / COARSE))) load();
    view.clear();
    const c = view.context;
    const [wide, high] = [COARSE * pixels.width, COARSE * pixels.height];
    pixels.draw(c, 0, 0, wide, high);
    const border = Math.round((view.width * original.value) / 100);
    if (border > 0) {
      c.save();
      c.beginPath();
      c.rect(0, 0, border, view.height);
      c.clip();
      shades.draw(c, 0, 0, wide, high);
      c.restore();
      c.fillStyle = colors.s2;
      c.fillRect(border - 1, 0, 2, view.height);
    }
    tile.clear();
    const size = COARSE * Math.floor(Math.min(tile.width, tile.height) / 2 / COARSE);
    const x = Math.round(tile.width / 2 - size);
    for (const i of [0, 1]) for (const j of [0, 1]) limits.draw(tile.context, x + i * size, j * size, size, size);
  }

  load();
  return {
    redraw: draw,
    frame() {
      if (view.dirty || tile.dirty) draw();
      view.dirty = tile.dirty = false;
    },
  };
}
