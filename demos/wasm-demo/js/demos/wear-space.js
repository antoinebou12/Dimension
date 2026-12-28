// A block that slides over a plate in 3D. It leaves a track, and its underside takes on the color of
// the plate.

import { sheet } from "../flat.js";
import { normalize } from "../math.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, mix, rgb } from "../view.js";

const CELL = 0.25;
const BLOCK = [16, 16];
const PLATE = [88, 56];
const HURRY = 600;
const HOLD = 6e3;
/** Depths are drawn this much larger than widths. */
const DEEPER = 8;
/** Speed of the block in the picture, in cells per second. */
const SPEED = 34;
const TALL = 3.4;
/** The block is used up when it has sunk this far, in millimeters. */
const LAST = -0.3;

export function mount(root, { Wear }) {
  let wear = null;
  let running = true;
  let dirty = true;
  let place = [0, 0];
  let time = 0;

  const shape = choice(root, "Shape", [["flat", "Cube"], ["round", "Round pin"], ["ridges", "Three ridges"]], "flat", start);
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "picture-and-map" }, left, right));
  const canvas = stage(left, "A block on a plate with a worn track", "grab");
  const view = new View(canvas, { target: [0, 0.6, 0], fit: [12.4, 7.4], yaw: 0.45, pitch: 0.72 });
  const map = sheet(right, "The underside of the block");
  const under = new Pixels(...BLOCK);
  legend(root, [["s2", "Block, and its film on the plate"], ["s1", "Plate, and its film on the block"]]);
  const say = caption(root);

  const row = controls(root);
  const path = row.select("Path", [["eight", "Figure eight"], ["line", "Back and forth"], ["hand", "By hand"]], "eight", () => {
    time = 0;
    dirty = true;
  });
  const hardness = row.slider("Hardness of the block", { min: 100, max: 900, step: 50, value: 250, format: (v) => `${v} N/mm²` }, set);
  const sticks = row.slider("Share that sticks", { min: 0, max: 90, step: 10, value: 60, format: (v) => `${v} %` }, set);
  const lifted = row.toggle("Lift the block", false, () => (dirty = true));
  row.button("New surfaces", start);
  const pause = row.button("Pause", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Resume";
  });

  const out = readouts(root, {
    block: "Lost by the block",
    plate: "Lost by the plate",
    onPlate: "Film on the plate",
    onBlock: "Film on the block",
    dust: "Dust",
  });

  function start() {
    wear?.free();
    wear = new Wear(shape.value, BLOCK, PLATE, CELL, HURRY, HOLD);
    place = Array.from(wear.place());
    time = 0;
    set();
  }

  function set() {
    wear.set(20, hardness.value, 400, sticks.value / 100);
    dirty = true;
  }

  /** Where the path wants the block, from 0 to 1 along both axes. */
  function wanted() {
    if (path.value === "line") return [0.5 + 0.5 * Math.sin(time), 0.5];
    return [0.5 + 0.5 * Math.sin(time), 0.5 + 0.5 * Math.sin(2 * time)];
  }

  function slide(to) {
    const last = wear.farthest();
    place = to.map((v, k) => Math.min(last[k], Math.max(0, v)));
    if (!lifted.checked) wear.slideTo(...place.map(Math.round));
    dirty = true;
  }

  function step(seconds) {
    if (path.value === "hand" || lifted.checked || wear.height < LAST) return;
    const last = wear.farthest();
    // Small steps, so that the block has about the same speed everywhere.
    let left = SPEED * Math.min(seconds, 0.05);
    while (left > 0) {
      const from = wanted();
      time += 0.01;
      const to = wanted();
      left -= Math.max(0.05, Math.hypot(...to.map((v, k) => (v - from[k]) * last[k])));
      slide(to.map((v, k) => v * last[k]));
    }
  }

  const xOf = (cell) => (cell - PLATE[0] / 2) * CELL;
  const zOf = (cell) => (cell - PLATE[1] / 2) * CELL;
  // The block gets shorter from below: its top sinks, and its underside stays on the plate.
  const raised = () => (lifted.checked ? 3 : 0);
  const top = () => TALL + DEEPER * wear.height + raised();

  draggable(view, () => [{
    at: [xOf(place[0] + BLOCK[0] / 2), top(), zOf(place[1] + BLOCK[1] / 2)],
    reach: 60,
    move: ([x, , z]) => {
      path.value = "hand";
      slide([x / CELL + PLATE[0] / 2 - BLOCK[0] / 2, z / CELL + PLATE[1] / 2 - BLOCK[1] / 2]);
    },
  }]);

  /** How much of a color shows through a film. */
  const cover = (film, limit) => (limit > 0 ? 0.9 * Math.min(1, film / limit) : 0);

  function drawPlate(limit) {
    const [nx, nz] = PLATE;
    const [worn, film] = [wear.plateWorn(), wear.plateFilm()];
    const height = (x, z) => {
      const i = Math.min(nz - 1, Math.max(0, z)) * nx + Math.min(nx - 1, Math.max(0, x));
      return DEEPER * (film[i] - worn[i]);
    };
    // The corner of four cells lies at their mean height.
    const corner = (x, z) => (height(x - 1, z - 1) + height(x, z - 1) + height(x - 1, z) + height(x, z)) / 4;
    const corners = new Float32Array((nx + 1) * (nz + 1));
    for (let z = 0; z <= nz; z++) for (let x = 0; x <= nx; x++) corners[z * (nx + 1) + x] = corner(x, z);
    const pale = mix(colors.s1, colors.stage, 0.45);
    // A few steps of color are enough, and mixing them once is fast.
    const tones = Array.from({ length: 17 }, (_, i) => mix(pale, colors.s2, i / 16));
    for (let z = 0; z < nz; z++) {
      for (let x = 0; x < nx; x++) {
        const k = z * (nx + 1) + x;
        const [a, b, c, d] = [corners[k], corners[k + 1], corners[k + nx + 2], corners[k + nx + 1]];
        const normal = normalize([a + d - b - c, 2 * CELL, a + b - c - d]);
        const fill = view.shade(tones[Math.round(16 * cover(film[z * nx + x], limit))], normal);
        const [x0, x1, z0, z1] = [xOf(x), xOf(x + 1), zOf(z), zOf(z + 1)];
        view.polygon([[x0, a, z0], [x1, b, z0], [x1, c, z1], [x0, d, z1]], { fill, stroke: fill, width: 0.6, lift: -50 });
      }
    }
    // The sides of the plate.
    const [x0, x1, z0, z1, floor] = [xOf(0), xOf(nx), zOf(0), zOf(nz), -1.4];
    for (const [p, q, normal] of [[[x0, z1], [x1, z1], [0, 0, 1]], [[x1, z1], [x1, z0], [1, 0, 0]], [[x1, z0], [x0, z0], [0, 0, -1]], [[x0, z0], [x0, z1], [-1, 0, 0]]]) {
      view.polygon([[p[0], floor, p[1]], [q[0], floor, q[1]], [q[0], 0, q[1]], [p[0], 0, p[1]]], { fill: view.shade(pale, normal), cull: true, lift: -60 });
    }
  }

  function drawBlock() {
    const [x, z] = place;
    const [width, depth] = BLOCK.map((n) => n * CELL);
    const high = top();
    const low = DEEPER * (wear.height + Math.min(...wear.underside())) + raised();
    const center = [xOf(x) + width / 2, (high + low) / 2, zOf(z) + depth / 2];
    view.box(center, [width / 2, (high - low) / 2, depth / 2], [0, 0, 0, 1], colors.s2, { alpha: lifted.checked ? 0.75 : 1 });
  }

  function drawMap(limit) {
    const film = wear.blockFilm();
    const height = wear.underside();
    const [nx] = BLOCK;
    const [own, other] = [rgb(mix(colors.s2, colors.stage, 0.35)), rgb(colors.s1)];
    under.paint((i) => {
      const t = cover(film[i], limit);
      const slope = i % nx ? height[i] - height[i - 1] : 0;
      const light = 1 - Math.min(0.5, 3 * Math.abs(slope));
      return own.map((v, k) => light * (v + t * (other[k] - v)));
    });
    map.clear();
    under.fit(map, { margin: 10 });
  }

  function draw() {
    const [onPlate, onBlock] = wear.filmLimits();
    view.clear();
    drawPlate(onPlate);
    drawBlock();
    view.flush();
    drawMap(onBlock);
    const names = ["block", "plate", "onBlock", "onPlate", "dust"];
    out.set(Object.fromEntries(Array.from(wear.volumes(), (v, i) => [names[i], `${digits(v, 3)} mm³`])));
    say(path.value === "hand"
      ? "Drag the block over the plate. The small picture shows its underside."
      : "Drag the block to draw your own track. The small picture shows its underside.");
    dirty = false;
  }

  start();
  for (let i = 0; i < 400; i++) step(1 / 60);
  draw();

  return {
    redraw: draw,
    frame(dt) {
      if (running) step(dt);
      if (dirty || view.dirty || map.dirty) {
        view.dirty = map.dirty = false;
        draw();
      }
    },
  };
}
