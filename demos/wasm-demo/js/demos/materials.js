// Progressive offline path tracer showcasing rough metals, frosted dielectrics, and random-walk SSS.

import { View } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["showcase", "4-material showcase"],
  ["subsurface-wax", "Subsurface wax"],
  ["subsurface-jade", "Subsurface jade"],
  ["frosted-dielectric", "Frosted emerald"],
  ["glass", "Clear glass"],
  ["rough-metal", "Brushed gold"],
  ["mirror", "Chrome mirror"],
  ["marble", "Marble SSS"],
];

const SIDE = 160;

export function mount(root, { MaterialStudio }) {
  const presetPick = choice(root, "Material", PRESETS, "showcase", () => restart());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Progressive path-traced studio showing mirror, rough metal, frosted dielectric, and subsurface scattering materials.", "square");
  const say = caption(right);
  const stats = readouts(right, {
    preset: "Preset",
    passes: "Samples / pixel",
    params: "Rough / IOR / MFP",
  });
  const bar = controls(right);
  const rough = bar.slider("Roughness", { min: 0, max: 80, value: 18, format: (v) => (v / 100).toFixed(2) }, () => restart());
  const ior = bar.slider("IOR (dielectric)", { min: 110, max: 240, value: 152, format: (v) => (v / 100).toFixed(2) }, () => restart());
  const mfp = bar.slider("SSS mean free path", { min: 5, max: 80, value: 24, format: (v) => (v / 100).toFixed(2) }, () => restart());
  const running = bar.toggle("Accumulating", true);
  bar.button("Restart render", () => restart());

  const view = new View(canvas, { flat: true });
  const off = document.createElement("canvas");
  off.width = SIDE;
  off.height = SIDE;
  const imgData = off.getContext("2d").createImageData(SIDE, SIDE);
  let studio = null;

  function restart() {
    studio?.free();
    studio = new MaterialStudio(
      SIDE,
      presetPick.value,
      rough.value / 100,
      ior.value / 100,
      mfp.value / 100,
      8,
    );
    // Render the first full pass immediately so the canvas is never blank.
    studio.add(SIDE * SIDE);
    paint();
    say(presetPick.value === "showcase"
      ? "Left to right: polished mirror, GGX brushed gold, Beer-Lambert frosted emerald glass, and random-walk subsurface wax."
      : "Warm backlight sits behind the sphere so translucency, refraction, and Fresnel grazing highlights stand out.");
  }

  function paint() {
    if (!studio) return;
    const rgb = studio.pixels();
    const dst = imgData.data;
    for (let i = 0, j = 0; i < rgb.length; i += 3, j += 4) {
      dst[j] = rgb[i];
      dst[j + 1] = rgb[i + 1];
      dst[j + 2] = rgb[i + 2];
      dst[j + 3] = 255;
    }
    off.getContext("2d").putImageData(imgData, 0, 0);
    stats.set({
      preset: PRESETS.find(([k]) => k === presetPick.value)?.[1] ?? presetPick.value,
      passes: `${studio.passes()} spp`,
      params: `${(rough.value / 100).toFixed(2)} / ${(ior.value / 100).toFixed(2)} / ${(mfp.value / 100).toFixed(2)}`,
    });
    draw();
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    c.imageSmoothingEnabled = false;
    c.drawImage(off, 0, 0, view.width, view.height);
  }

  restart();
  return {
    redraw: draw,
    frame() {
      if (studio && running.checked && studio.passes() < 64) {
        studio.add(Math.floor(SIDE * SIDE / 4));
        paint();
      } else if (view.dirty) {
        draw();
      }
    },
  };
}
