// A ball and a block from one material, with its roughness, index of refraction and size.

import { View } from "../view.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";
import { TracedPicture, percent } from "../materials.js";

const [WIDTH, HEIGHT] = [320, 220];
const MADE = [
  ["glass", "Glass"], ["green-glass", "Green glass"], ["thin-glass", "Thin window glass"], ["bubble", "Soap bubble"],
  ["mirror", "Silver mirror"], ["gold", "Gold"], ["copper", "Copper"],
  ["pottery", "Glazed pottery"], ["car-paint", "Car paint"], ["wax", "Wax (a guess)"], ["paper", "Paper"],
];
const ROUGH = ["glass", "green-glass", "gold", "copper", "pottery", "car-paint", "wax"];
const BENDS = ["glass", "green-glass", "thin-glass", "bubble", "pottery", "car-paint", "wax"];
const WORDS = {
  glass: "Make it rough and the block gets frosted, although the glass inside stays clear.",
  "green-glass": "The color comes from the way inside: every millimeter swallows a part of the red and blue light. Make the ball larger, and the glass gets darker.",
  "thin-glass": "The two sides of the glass are so close that light goes straight on. Only the reflections show that something is there.",
  bubble: "Light reflected at the front and at the back of the film meets again. Some colors get stronger and others vanish, depending on how thick the film is. Water runs down, so the film is thicker at the bottom.",
  mirror: "Silver reflects 92 to 97% of the light, each ray in one direction.",
  gold: "Gold swallows blue light, so its reflection is yellow.",
  copper: "Copper swallows more blue and green than red.",
  pottery: "A clear glaze on blue paint. The white reflection comes from the glaze, and the blue from below it.",
  "car-paint": "A smooth clear coat on rough red metal: sharp reflections on top of blurred ones.",
  wax: "Light gets into the wax and comes out somewhere else, so edges look soft and glow. The numbers are a guess that looks like wax, not a measurement.",
  paper: "Light leaves paper in all directions, so it looks the same from everywhere.",
};

export function mount(root, wasm) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A ball and a block from the chosen material, with a lamp behind them");
  Object.assign(canvas.style, { height: "auto", aspectRatio: `${WIDTH} / ${HEIGHT}`, touchAction: "pan-y" });
  const side = h("div");
  split.append(side);
  const measured = wasm.measuredMaterials();
  const bar = controls(side);
  const options = [...measured.map((name) => [name, `${name} (measured)`]), ...MADE];
  const what = bar.select("Material", options, "Marble", () => start());
  const roughness = bar.slider("Roughness", { min: 0, max: 1, step: 0.05, value: 0.1, format: (v) => v.toFixed(2) }, () => start());
  const index = bar.slider("Index of refraction", { min: 1, max: 2.5, step: 0.05, value: 1.5, format: (v) => v.toFixed(2) }, () => start());
  const size = bar.slider("Radius of the ball", { min: 0, max: 3, step: 0.05, value: 1, format: (v) => `${digits(10 ** v, 2)} mm` }, () => start());
  const numbers = readouts(side, {
    paths: "Paths per pixel", noise: "Noise", front: "Reflected if seen from the front", scatter: "Way until light turns", absorb: "Way until light is gone",
  });
  const say = caption(root);

  const view = new View(canvas, { flat: true });
  const picture = new TracedPicture(wasm, WIDTH, HEIGHT);

  function start() {
    const name = what.value;
    const known = wasm.measuredIndex(name);
    const free = wasm.freePaths(name, 1);
    roughness.input.disabled = !measured.includes(name) && !ROUGH.includes(name);
    index.input.disabled = !BENDS.includes(name);
    size.input.disabled = !free.some(Number.isFinite);
    picture.start(name, roughness.value, known ?? index.value, 10 ** size.value);
    const bends = known ?? (BENDS.includes(name) ? index.value : null);
    const length = (mm) => (mm === undefined ? "does not get in" : Number.isFinite(mm) ? `${digits(mm, 2)} mm` : "never");
    numbers.set({
      front: bends ? `${(100 * wasm.smoothSurface(0, bends)[0]).toFixed(1)}%` : "–",
      scatter: length(free[0]),
      absorb: length(free[1]),
    });
    say(WORDS[name] ?? `Measured on real ${name.toLowerCase()}. A small ball lets a lot of light through and glows at its edge. A large one looks solid. The two ways are for green light.`);
    show();
  }

  function show() {
    numbers.set({ paths: picture.paths, noise: percent(picture.noise) });
    view.dirty = true;
  }

  start();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (picture.tick()) show();
      if (!view.dirty) return;
      view.dirty = false;
      view.clear();
      picture.pixels.fit(view, { smooth: true });
    },
  };
}
