// Synchronous double-buffered Conway's Game of Life (plus HighLife and Seeds).

import { Pixels } from "../pixels.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { View } from "../view.js";

const WIDTH = 140;
const HEIGHT = 78;
const PATTERNS = [
  ["gun", "Glider gun"],
  ["pulsar", "Pulsar"],
  ["r-pentomino", "R-pentomino"],
  ["glider", "Glider"],
  ["random", "Random"],
];
const RULES = [
  ["conway", "Conway (B3/S23)"],
  ["highlife", "HighLife (B36/S23)"],
  ["seeds", "Seeds (B2/S)"],
];

function isDark() {
  return document.documentElement.getAttribute("data-theme") === "dark";
}

export function mount(root, { GameOfLifeLab }) {
  let seed = 1;
  const pattern = choice(root, "Pattern", PATTERNS, "gun", (value) => {
    seed += 1;
    loadPattern(value);
  });
  const canvas = stage(root, "Conway's Game of Life grid. Click or drag to toggle cells", "paint");
  const bar = controls(root);
  bar.select("Rule", RULES, "conway", (value) => {
    life.setRule(value);
    setNote(ruleCaption(value));
  });
  const speed = bar.slider("Speed", { min: 1, max: 30, step: 1, value: 12, format: (v) => `${v} gen/s` });
  const wrap = bar.toggle("Wrap edges", true, (checked) => life.setWrap(checked));
  let running = true;
  const playBtn = bar.button("Pause", () => {
    running = !running;
    playBtn.textContent = running ? "Pause" : "Play";
  });
  bar.button("Step", () => {
    life.step(1);
    dirty = true;
  });
  bar.button("Clear", () => {
    life.clear();
    dirty = true;
  });

  const out = readouts(root, {
    generation: "Generation",
    alive: "Alive",
    density: "Density",
  });
  const setNote = caption(root);

  const life = new GameOfLifeLab(WIDTH, HEIGHT);
  life.setWrap(wrap.checked);
  const view = new View(canvas, { flat: true });
  const pixels = new Pixels(WIDTH, HEIGHT);
  let dirty = true;
  let elapsed = 0;
  let drawing = false;
  let lastCell = "";

  function ruleCaption(rule) {
    if (rule === "highlife") return "HighLife (B36/S23) behaves like Conway but also births cells with 6 neighbors.";
    if (rule === "seeds") return "Seeds (B2/S) clears every living cell each step, creating explosive waves from pairs.";
    return "Conway (B3/S23): warm cells were just born, cool blue cells have survived for many generations.";
  }

  function loadPattern(name) {
    life.clear();
    const cx = name === "gun" ? Math.floor(WIDTH * 0.32) : Math.floor(WIDTH / 2);
    const cy = name === "gun" ? Math.floor(HEIGHT * 0.34) : Math.floor(HEIGHT / 2);
    life.stamp(name, cx, cy, seed);
    dirty = true;
  }

  function gridPoint(event) {
    const rect = canvas.getBoundingClientRect();
    const scale = Math.min(view.width / WIDTH, view.height / HEIGHT);
    const offsetX = (view.width - WIDTH * scale) / 2;
    const offsetY = (view.height - HEIGHT * scale) / 2;
    const px = ((event.clientX - rect.left) / rect.width) * view.width;
    const py = ((event.clientY - rect.top) / rect.height) * view.height;
    return [
      Math.floor((px - offsetX) / scale),
      Math.floor((py - offsetY) / scale),
    ];
  }

  function paintCell(event) {
    const [gx, gy] = gridPoint(event);
    if (gx < 0 || gx >= WIDTH || gy < 0 || gy >= HEIGHT) return;
    const key = `${gx},${gy}`;
    if (key === lastCell) return;
    lastCell = key;
    life.setCell(gx, gy, true);
    dirty = true;
  }

  canvas.addEventListener("pointerdown", (event) => {
    canvas.setPointerCapture(event.pointerId);
    drawing = true;
    lastCell = "";
    paintCell(event);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (drawing) paintCell(event);
  });
  for (const end of ["pointerup", "pointercancel"]) {
    canvas.addEventListener(end, () => {
      drawing = false;
      lastCell = "";
    });
  }

  function draw() {
    view.clear();
    pixels.rgba(life.rgba(isDark())).fit(view, { smooth: false });
    const alive = life.alive();
    out.set({
      generation: life.generation().toLocaleString("en"),
      alive: alive.toLocaleString("en"),
      density: `${((alive / (WIDTH * HEIGHT)) * 100).toFixed(1)}%`,
    });
    dirty = false;
  }

  loadPattern(pattern.value);
  setNote(ruleCaption("conway"));
  draw();
  return {
    redraw: () => {
      dirty = true;
      draw();
    },
    frame(dt) {
      if (running) {
        elapsed += dt;
        const interval = 1 / speed.value;
        if (elapsed >= interval) {
          const steps = Math.min(4, Math.floor(elapsed / interval));
          elapsed -= steps * interval;
          life.step(steps);
          dirty = true;
        }
      }
      if (dirty || view.dirty) draw();
      view.dirty = false;
    },
  };
}
