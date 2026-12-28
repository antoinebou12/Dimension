// Interactive falling sand cellular automaton painted straight onto a crisp pixel buffer.

import { Pixels } from "../pixels.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { View } from "../view.js";

const WIDTH = 200;
const HEIGHT = 112;
const ELEMENTS = [
  ["1", "Sand"],
  ["2", "Water"],
  ["3", "Stone"],
  ["4", "Wood"],
  ["5", "Fire"],
  ["0", "Erase"],
];
const PRESETS = [
  ["waterfall", "Waterfall"],
  ["hourglass", "Hourglass"],
  ["sandpile", "Sandpile"],
];

function isDark() {
  return document.documentElement.getAttribute("data-theme") === "dark";
}

export function mount(root, { FallingSandLab }) {
  const brush = choice(root, "Element", ELEMENTS, "1");
  const canvas = stage(root, "Falling sand simulation grid. Drag to paint the chosen element", "paint");
  const bar = controls(root);
  const preset = bar.select("Preset", PRESETS, "waterfall", (value) => {
    world.loadPreset(value);
    dirty = true;
  });
  const radius = bar.slider("Brush size", { min: 1, max: 10, step: 1, value: 3, format: (v) => `${v} px` });
  let running = true;
  const playBtn = bar.button("Pause", () => {
    running = !running;
    playBtn.textContent = running ? "Pause" : "Play";
  });
  bar.button("Step", () => {
    world.step(1);
    dirty = true;
  });
  bar.button("Clear", () => {
    world.clear();
    dirty = true;
  });

  const out = readouts(root, {
    sand: "Sand",
    water: "Water",
    fire: "Fire",
    steam: "Steam",
  });
  const setNote = caption(root);

  const world = new FallingSandLab(WIDTH, HEIGHT, 42);
  world.loadPreset(preset.value);
  const view = new View(canvas, { flat: true });
  const pixels = new Pixels(WIDTH, HEIGHT);
  let dirty = true;
  let lastPoint = null;

  function gridPoint(event) {
    const rect = canvas.getBoundingClientRect();
    const scale = Math.min(view.width / WIDTH, view.height / HEIGHT);
    const drawW = WIDTH * scale;
    const drawH = HEIGHT * scale;
    const offsetX = (view.width - drawW) / 2;
    const offsetY = (view.height - drawH) / 2;
    const px = ((event.clientX - rect.left) / rect.width) * view.width;
    const py = ((event.clientY - rect.top) / rect.height) * view.height;
    return [
      Math.floor((px - offsetX) / scale),
      Math.floor((py - offsetY) / scale),
    ];
  }

  function paintLine(from, to) {
    const steps = Math.max(Math.abs(to[0] - from[0]), Math.abs(to[1] - from[1]), 1);
    const element = Number(brush.value);
    for (let i = 0; i <= steps; i++) {
      const gx = Math.round(from[0] + ((to[0] - from[0]) * i) / steps);
      const gy = Math.round(from[1] + ((to[1] - from[1]) * i) / steps);
      world.paint(gx, gy, radius.value, element);
    }
    dirty = true;
  }

  canvas.addEventListener("pointerdown", (event) => {
    canvas.setPointerCapture(event.pointerId);
    const point = gridPoint(event);
    lastPoint = point;
    paintLine(point, point);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!lastPoint) return;
    const point = gridPoint(event);
    paintLine(lastPoint, point);
    lastPoint = point;
  });
  for (const end of ["pointerup", "pointercancel"]) {
    canvas.addEventListener(end, () => {
      lastPoint = null;
    });
  }

  function draw() {
    view.clear();
    pixels.rgba(world.rgba(isDark())).fit(view, { smooth: false });
    const counts = world.counts();
    out.set({
      sand: counts[1].toLocaleString("en"),
      water: counts[2].toLocaleString("en"),
      fire: counts[5].toLocaleString("en"),
      steam: counts[6].toLocaleString("en"),
    });
    setNote("Drag on the grid to pour sand or water, build stone bowls, lay wood bridges, or ignite flames.");
    dirty = false;
  }

  draw();
  return {
    redraw: () => {
      dirty = true;
      draw();
    },
    frame() {
      if (running) {
        world.step(1);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      view.dirty = false;
    },
  };
}
