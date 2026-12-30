// Twenty balls from different materials, and the test in which all of them must disappear.

import { View, colors } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { TracedPicture, percent } from "../traced-picture.js";

const [WIDTH, HEIGHT] = [540, 360];
const ROWS = [
  "Gold reflects at the surface only. The tiny mirrors of a rough surface point in many directions, so the picture in it gets blurred.",
  "Glass lets most of the light through. If it is rough, light gets another direction on the way in and once more on the way out.",
  "Light gets in here, hits particles, and comes out somewhere else. The numbers for that were measured on real things.",
  "From left to right: a mirror, glass that swallows red and blue, a film with colors from waves, and two kinds of clear coat.",
];

export function mount(root, wasm) {
  const light = choice(root, "Light", [["gallery", "Studio"], ["furnace", "White furnace test"]], "gallery", () => start());
  const canvas = stage(root, "Twenty balls on stairs, each from another material");
  Object.assign(canvas.style, { height: "auto", aspectRatio: `${WIDTH} / ${HEIGHT}`, touchAction: "pan-y" });
  const say = caption(root);
  const bar = controls(root);
  iconButton(bar, "again", "Start again", () => start());
  const numbers = readouts(root, { paths: "Paths per pixel", noise: "Noise", low: "Darkest pixel", high: "Brightest pixel" });

  const view = new View(canvas, { flat: true });
  const picture = new TracedPicture(wasm, WIDTH, HEIGHT);
  const names = wasm.galleryNames();
  const places = wasm.galleryPlaces(WIDTH / HEIGHT);
  let chosen = 0;

  function start() {
    picture.start(light.value);
    show();
  }

  function show() {
    const { paths, noise, range } = picture;
    const furnace = light.value === "furnace";
    const [low, high] = [...range].map((v) => `× ${v.toFixed(2)}`);
    // The darkest and the brightest pixel only mean something if all should be equal.
    for (const cell of root.querySelectorAll('[data-value="low"], [data-value="high"]')) cell.parentElement.style.display = furnace ? "" : "none";
    numbers.set({ paths, noise: percent(noise), low, high });
    say(furnace
      ? "The same light comes from everywhere, and no material swallows any of it now. So each ball sends on exactly what it gets, and you must not see it. What is left is noise, and it fades."
      : `${names[chosen]}. ${ROWS[Math.floor(chosen / 5)]}`);
    view.dirty = true;
  }

  function draw() {
    view.dirty = false;
    view.clear();
    const { x, y, scale } = picture.pixels.fit(view, { smooth: true });
    if (light.value === "furnace") return;
    const [u, v, r] = places.subarray(3 * chosen, 3 * chosen + 3).map((p) => p * HEIGHT * scale);
    const c = view.context;
    for (const [color, width] of [["rgba(0, 0, 0, 0.6)", 4], [colors.s2, 2]]) {
      c.strokeStyle = color;
      c.lineWidth = width;
      c.beginPath();
      c.arc(x + u, y + v, 1.12 * r, 0, 7);
      c.stroke();
    }
  }

  const point = (event) => {
    const box = canvas.getBoundingClientRect();
    const at = [(event.clientX - box.left) / box.height, (event.clientY - box.top) / box.height];
    const far = names.map((_, i) => Math.hypot(at[0] - places[3 * i], at[1] - places[3 * i + 1]));
    const nearest = far.indexOf(Math.min(...far));
    if (nearest !== chosen) {
      chosen = nearest;
      show();
    }
  };
  canvas.addEventListener("pointermove", point);
  canvas.addEventListener("pointerdown", point);

  start();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (picture.tick()) show();
      if (view.dirty) draw();
    },
  };
}
