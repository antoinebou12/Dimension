// The same picture with a few colors, in eight ways side by side, with sharp square pixels.

import { caption, choice, controls, h, stage } from "../ui.js";

const SCENES = [["ball", "Ball"], ["ring", "Ring"], ["sunset", "Evening sky"]];
const PALETTES = [
  ["gray", "Gray"],
  ["rgb", "Levels of red, green and blue"],
  ["greens", "4 greens of the first Game Boy"],
  ["sixteen", "16 colors of PICO-8"],
];
const METHODS = [
  ["closest", "Closest color"],
  ["bayer4", "Bayer 4 × 4"],
  ["bayer8", "Bayer 8 × 8"],
  ["blue", "Blue noise"],
  ["gradient", "Gradient noise"],
  ["floyd", "Floyd-Steinberg"],
  ["jarvis", "Jarvis"],
  ["atkinson", "Atkinson"],
];
/** The binding makes pictures of up to 640 × 640 pixels, but more than this is slow. */
const MOST = 480;

export function mount(root, { DitherLab }) {
  const scene = choice(root, "Scene", SCENES, "sunset", () => (dirty = true));
  const grid = h("div", { style: "display: grid; gap: 0.75rem; grid-template-columns: repeat(auto-fit, minmax(max(8.5rem, 30%), 1fr))" });
  root.append(grid);
  const cards = [["original", "All colors"], ...METHODS].map(([key, title]) => {
    const note = h("p", { class: "note", "data-value": key }, "–");
    const card = h("div", {}, h("h3", {}, title));
    grid.append(card);
    const picture = sharp(card, key === "original" ? "The picture with all colors" : `The picture with few colors: ${title}`);
    card.append(note);
    return { key, card, picture, note };
  });
  const say = caption(root);
  const bar = controls(root);
  const palette = bar.select("Colors", PALETTES, "sixteen", () => (dirty = true));
  const levels = bar.slider("Levels", { min: 2, max: 16, value: 2 }, () => (dirty = true));
  const pixel = bar.slider("Size of a pixel", { min: 1, max: 6, value: 2 }, () => (dirty = true));

  let dirty = true;

  function draw() {
    dirty = false;
    // As many pixels as fit into the column, so that no picture is ever stretched.
    const ratio = window.devicePixelRatio || 1;
    const room = Math.floor(cards[0].card.clientWidth * ratio);
    const scale = Math.max(1, Math.round(pixel.value * ratio), Math.ceil(room / MOST));
    const width = 4 * Math.max(8, Math.floor(room / scale / 4));
    const height = (3 * width) / 4;
    const list = palette.value === "greens" || palette.value === "sixteen";
    levels.input.disabled = list;
    const lab = new DitherLab(scene.value, palette.value, levels.value, width, height);
    for (const { key, picture, note } of cards) {
      picture.resize(width, height, scale);
      if (key === "original") {
        picture.put(lab.original());
        note.textContent = `${width} × ${height} pixels`;
        continue;
      }
      const few = lab.dither(key, 0);
      picture.put(few.pixels());
      note.textContent = `${(100 * few.error).toFixed(1)}% off, ${Math.round(100 * few.light)}% of the light`;
      few.free();
    }
    lab.free();
    say(list
      ? "The first number tells how far the shades are off if you look from a distance. A small palette cannot show every color, so something always stays."
      : `With ${levels.value} levels, each pixel has one of ${palette.value === "gray" ? levels.value : levels.value ** 3} colors. The first number tells how far the shades are off if you look from a distance.`);
  }

  new ResizeObserver(() => (dirty = true)).observe(grid);
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty) draw();
    },
  };
}

/**
 * A canvas where each pixel of the picture is a square of `scale` pixels of the screen.
 *
 * With any other size, some pixels would be larger than others, and a dithered picture would get
 * stripes that are not part of it.
 */
function sharp(root, label) {
  const frame = h("div", { style: "line-height: 0" });
  root.append(frame);
  const canvas = stage(frame, label);
  Object.assign(canvas.style, { imageRendering: "pixelated", border: "none", borderRadius: "0" });
  const context = canvas.getContext("2d");
  return {
    resize(width, height, scale) {
      // A new size clears the canvas, so only set it if it changes.
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      const css = scale / (window.devicePixelRatio || 1);
      canvas.style.width = `${width * css}px`;
      canvas.style.height = `${height * css}px`;
    },
    put(bytes) {
      context.putImageData(new ImageData(new Uint8ClampedArray(bytes), canvas.width, canvas.height), 0, 0);
    },
  };
}
