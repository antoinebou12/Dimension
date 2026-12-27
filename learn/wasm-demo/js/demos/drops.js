// Small water: drops that merge, sit on a floor, climb in thin tubes, and grow out of mist.

import { View, colors, rgb } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [COLUMNS, ROWS] = [160, 100];
/** Surface tension divided by the difference of the densities, in cells and steps. */
const TENSION = 0.095 / 2.2;
/** The length in mm below which surface tension wins for real water on Earth. */
const CAPILLARY = 2.71;
const PLANETS = { earth: ["Earth", 1], moon: ["Moon", 1 / 6.05], none: ["None", 0] };
/** Computing time for one picture, in ms. */
const BUDGET = 9;
const FASTEST = 8;

const TUBES = [[34, 5], [66, 10], [106, 20]];
const inTube = (x) => TUBES.some(([left, gap]) => x === left - 1 || x === left - 2 || x === left + gap || x === left + gap + 1);

const SCENES = {
  merge: {
    name: "Two drops",
    width: 4, gravity: "none", wetting: 0.75,
    say: "Two drops touch and become one. The surface pulls itself together, swings a few times, and comes to rest as a circle. Click to add a drop.",
    fill: (lab) => {
      lab.addDrop(60, 50, 19, 0, 0);
      lab.addDrop(101, 50, 19, 0, 0);
    },
  },
  floor: {
    name: "On a floor",
    width: 8, gravity: "earth", wetting: 0.6,
    say: "Change how much the floor likes water: the drop rolls itself up, or it spreads. In a wider picture, the drop is larger, and gravity presses it flat.",
    solid: (x, y) => y < 3,
    fill: (lab) => lab.addDrop(80, 34, 21, 0, 0),
  },
  tubes: {
    name: "Thin tubes",
    width: 20, gravity: "earth", wetting: 1.05,
    say: "The walls like water, so it climbs, and higher in a thinner tube. With walls that do not like water, it goes down instead.",
    solid: (x, y) => y < 2 || x < 2 || x >= COLUMNS - 2 || (y > 8 && y < 92 && inTube(x)),
    wet: (x, y) => y < 28,
  },
  mist: {
    name: "Mist",
    width: 4, gravity: "none", wetting: 0.75,
    say: "The box starts with the same amount everywhere. That is not stable: each small difference grows, drops appear by themselves, and large ones eat small ones. What leaves on one side comes back on the other.",
    fill: (lab, seed) => lab.mist(0.72, seed),
  },
};

export function mount(root, { DropLab }) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "merge", () => load());
  const canvas = stage(root, "Water in blue and vapor in the color of the background. Click to add a drop.");
  canvas.style.aspectRatio = `${COLUMNS} / ${ROWS}`;
  canvas.style.height = "auto";
  canvas.style.cursor = "crosshair";
  const say = caption(root);
  const bar = controls(root);
  const show = bar.select("Show", [["water", "Water"], ["speed", "Speed"]], "water", () => (dirty = true));
  const wetting = bar.slider("How much walls like water", { min: 0.3, max: 1.8, step: 0.05, value: 0.75, format: (v) => words(v) }, () => settings());
  const width = bar.slider("Width of the picture", { min: 2, max: 24, value: 4, format: (v) => `${v} mm` }, () => settings());
  const planet = bar.select("Gravity", Object.entries(PLANETS).map(([id, [name]]) => [id, name]), "none", () => settings());
  const run = bar.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { cell: "Size of a cell", slow: "Slower than real water", time: "Computing time for a step", rate: "Cells per second" });

  const view = new View(canvas, { flat: true });
  const pixels = new Pixels(COLUMNS, ROWS);
  const watch = new Stopwatch();
  let lab = null;
  let walls = [];
  let running = true;
  let dirty = true;
  let seed = 1;

  function words(v) {
    // The angle of the edge of a drop, measured in the simulation.
    if (v < 0.45) return "hardly";
    if (v < 0.7) return "a little";
    if (v < 0.85) return "neither";
    return v < 1.3 ? "yes" : "very much";
  }

  function settings() {
    const cell = width.value / COLUMNS;
    lab.setOptions(TENSION * (cell / CAPILLARY) ** 2 * PLANETS[planet.value][1], wetting.value, 0.7);
    // Tension, density and size together set how fast a drop swings, here and in reality.
    const real = Math.sqrt((1000 * (cell / 1000) ** 3) / 0.0728);
    const own = Math.sqrt(2.3 / 0.095);
    numbers.set({ cell: `${digits(cell, 2)} mm`, slow: `${Math.round(1 / ((60 * FASTEST * real) / own))} times` });
  }

  function load() {
    const { width: w, gravity, wetting: wet } = SCENES[scene.value];
    [width.value, planet.value, wetting.value] = [w, gravity, wet];
    restart();
  }

  function restart() {
    lab?.free();
    lab = new DropLab(COLUMNS, ROWS);
    settings();
    const { solid = () => false, wet = () => false, fill, say: text } = SCENES[scene.value];
    const mask = (test) => Uint8Array.from({ length: COLUMNS * ROWS }, (_, i) => Number(test(i % COLUMNS, Math.floor(i / COLUMNS))));
    walls = mask(solid);
    lab.fill(mask(wet), walls);
    fill?.(lab, seed++);
    say(text);
    watch.value = 0;
    dirty = true;
  }

  canvas.addEventListener("pointerdown", (e) => {
    const box = canvas.getBoundingClientRect();
    const [x, y] = [((e.clientX - box.left) / box.width) * COLUMNS, (1 - (e.clientY - box.top) / box.height) * ROWS];
    lab.addDrop(x, y, 9, 0, 0);
    dirty = true;
  });

  function draw() {
    const speed = show.value === "speed";
    const values = speed ? lab.speed() : lab.density();
    const [none, some, wall] = [rgb(colors.stage), rgb(speed ? colors.s2 : colors.s1), rgb(colors.shape)];
    const [low, high] = speed ? [0, 0.06] : [0.15, 2.3];
    const { data } = pixels.image;
    for (let row = 0; row < ROWS; row++) {
      // The first row of an image is on top, and the first row of the fluid at the bottom.
      const to = (ROWS - 1 - row) * COLUMNS;
      for (let i = 0; i < COLUMNS; i++) {
        const cell = row * COLUMNS + i;
        const part = Math.max(0, Math.min(1, (values[cell] - low) / (high - low)));
        for (let k = 0; k < 3; k++) data[4 * (to + i) + k] = walls[cell] ? wall[k] : none[k] + (some[k] - none[k]) * part;
      }
    }
    pixels.context.putImageData(pixels.image, 0, 0);
    view.clear();
    pixels.fit(view, { smooth: true });
    view.flush();
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (running) {
        const times = Math.max(1, Math.min(FASTEST, Math.floor(BUDGET / (watch.value || 1.2))));
        const start = performance.now();
        lab.step(times);
        const spent = (performance.now() - start) / times;
        watch.value += (spent - watch.value) * (watch.value ? 0.08 : 1);
        numbers.set({ time: `${digits(watch.value, 2)} ms`, rate: `${digits((COLUMNS * ROWS) / watch.value / 1000, 2)} million` });
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
