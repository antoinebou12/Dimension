// A picture with few colors next to the original, with sharp square pixels.

import { colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const SCENES = [
  ["sphere-ramp", "Sphere & ramp"],
  ["torus-shaded", "Shaded torus"],
  ["color-gradient", "Sunset gradient"],
];

const METHODS = [
  ["threshold", "Threshold (none)"],
  ["bayer2", "Bayer 2x2"],
  ["bayer4", "Bayer 4x4"],
  ["bayer8", "Bayer 8x8"],
  ["floyd", "Floyd-Steinberg"],
  ["atkinson", "Atkinson"],
  ["blue-noise", "Blue noise"],
  ["ign", "Fractional IGN"],
];

/** The binding makes pictures of up to 320 × 240 pixels. */
const MOST = 320;
/** How many pixels the zoom shows. */
const ZOOM = [32, 24];

export function mount(root, { DitherLab }) {
  const scenePick = choice(root, "Scene", SCENES, "sphere-ramp", () => renderNow());
  const methodPick = choice(root, "Method", METHODS, "ign", () => renderNow());
  const pair = h("div", { class: "pair" });
  const cells = ["Original", "Few colors"].map((title) => h("div", {}, h("h3", {}, title)));
  pair.append(...cells);
  root.append(pair);
  const pictures = [
    sharp(cells[0], "The original picture with smooth colors"),
    sharp(cells[1], "The same picture with only a few levels of red, green and blue"),
  ];
  const title = cells[1].querySelector("h3");

  const lower = h("div", { class: "pair" });
  root.append(lower);
  const [zoomCell, side] = [h("div", {}, h("h3", {}, "Under the pointer")), h("div")];
  lower.append(zoomCell, side);
  const zoom = sharp(zoomCell, "A small part of the picture with few colors, enlarged");
  const stats = readouts(side, {
    size: "Pixels",
    levels: "Levels per color",
    mse: "Error of single pixels",
    lowpass: "Error of 4 × 4 pixels",
  });
  const bar = controls(side);
  const levels = bar.slider("Quantization levels", { min: 2, max: 16, value: 3 }, () => renderNow());
  const pixel = bar.slider("Size of a pixel", { min: 1, max: 8, value: 3 }, () => renderNow());
  const strength = bar.slider("IGN amplitude", { min: 0, max: 200, value: 100, format: (v) => (v / 100).toFixed(2) }, () => renderNow());
  const animate = bar.toggle("Animate IGN phase", false);
  const say = caption(root);

  let lab = null;
  let [width, height] = [0, 0];
  let phase = 0;
  let focus = [0.5, 0.35];
  let dirty = true;

  /** Takes as many pixels as fit into the column, so the picture is never stretched. */
  function resize() {
    const ratio = window.devicePixelRatio || 1;
    const room = Math.floor(cells[0].clientWidth * ratio);
    const scale = Math.max(1, Math.round(pixel.value * ratio), Math.ceil(room / MOST));
    const wide = 4 * Math.max(8, Math.floor(room / scale / 4));
    if (wide !== width) {
      lab?.free();
      [width, height] = [wide, (3 * wide) / 4];
      lab = new DitherLab(width, height);
    }
    for (const picture of pictures) picture.resize(width, height, scale);
    zoom.resize(...ZOOM, Math.max(1, Math.floor(room / ZOOM[0])));
  }

  function renderNow() {
    resize();
    const errors = JSON.parse(lab.render(scenePick.value, methodPick.value, levels.value, strength.value / 100, phase));
    [lab.originalPixels(), lab.ditheredPixels()].forEach((bytes, i) => pictures[i].put(bytes));
    const name = METHODS.find(([key]) => key === methodPick.value)[1];
    title.textContent = name;
    stats.set({
      size: `${width} × ${height}`,
      levels: String(errors.levels),
      mse: errors.mse.toFixed(4),
      lowpass: errors.lowpass_error.toFixed(4),
    });
    say(methodPick.value === "threshold"
      ? "Each pixel takes the closest level. Smooth surfaces turn into bands with hard edges."
      : methodPick.value === "ign"
        ? "This noise is one short formula, so a graphics card can compute it for each pixel. With another phase in each frame, the eye mixes the frames too."
        : "Each pixel alone is wrong, but a group of them has nearly the right brightness. That is why the error of 4 × 4 pixels is small.");
    enlarge();
  }

  /** Shows the pixels around the pointer. */
  function enlarge() {
    const at = [width, height].map((size, i) =>
      Math.max(0, Math.min(size - ZOOM[i], Math.round(focus[i] * size - ZOOM[i] / 2))));
    zoom.context.drawImage(pictures[1].canvas, ...at, ...ZOOM, 0, 0, ...ZOOM);
    for (const { mark, canvas } of pictures) {
      const css = parseFloat(canvas.style.width) / width;
      Object.assign(mark.style, {
        left: `${at[0] * css}px`, top: `${at[1] * css}px`,
        width: `${ZOOM[0] * css}px`, height: `${ZOOM[1] * css}px`,
        outlineColor: colors.s2,
      });
    }
  }

  for (const { canvas } of pictures) {
    canvas.style.cursor = "crosshair";
    canvas.addEventListener("pointermove", (event) => {
      const box = canvas.getBoundingClientRect();
      focus = [(event.clientX - box.left) / box.width, (event.clientY - box.top) / box.height];
      enlarge();
    });
  }
  zoom.mark.hidden = true;
  new ResizeObserver(() => (dirty = true)).observe(pair);

  renderNow();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      const moving = animate.checked && methodPick.value === "ign";
      if (moving) phase = (phase + dt * 18) % 64;
      if (!moving && !dirty) return;
      dirty = false;
      renderNow();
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
  const frame = h("div", { style: "position: relative; line-height: 0" });
  root.append(frame);
  const canvas = stage(frame, label);
  const mark = h("div", { style: "position: absolute; pointer-events: none; outline: 2px solid" });
  frame.append(mark);
  Object.assign(canvas.style, { imageRendering: "pixelated", border: "none", borderRadius: "0" });
  const context = canvas.getContext("2d");
  return {
    canvas,
    context,
    mark,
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
