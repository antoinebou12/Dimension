// A block rubs on a painted plate. The microscope shows the peaks under it, which lose their paint first.

import { box, letters, sheet, stroke } from "../flat.js";
import { percent } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { Textured } from "../textured.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, fade, mix, rgb } from "../view.js";

const METAL = "#aeb6bf";
/** Each pass counts for this many. */
const HURRY = 10;
/** Speed of the block in the picture, in cells per second. */
const SPEED = 95;
/** Height of the block and thickness of the plate in the picture, in millimeters. */
const [TALL, THICK] = [0.55, 0.16];

export function mount(root, { DecalWearPlate }) {
  const [WIDTH, HEIGHT, BLOCK] = DecalWearPlate.size();
  const CELL = DecalWearPlate.cell();
  const canvas = stage(root, "A steel block that rubs on a plate with a printed picture", "grab");
  const view = new View(canvas, { target: [0, 0, 0.1], fit: [2.75, 1.75], yaw: 0.25, pitch: 0.95 });
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "pair", style: "margin-top: 0.75rem" }, left, right));
  const lens = sheet(left, "The cells under the block, with those that touch it", "low");
  const cut = sheet(right, "A cut through the plate, its paint and the block", "low");
  legend(root, [["bad", "Places that touch the block now"], ["muted", "Bare metal"], ["s1", "Block"]]);
  const say = caption(root);

  const row = controls(root);
  const load = row.slider("Load", { min: 2, max: 60, step: 1, value: 20, format: (v) => `${v} N` }, (v) => {
    plate.setLoad(v);
    dirty = true;
  });
  const rough = row.slider("Roughness", { min: 0.5, max: 6, step: 0.5, value: 4, format: (v) => `${v} µm` }, () => start());
  const paint = row.slider("Paint", { min: 1, max: 12, step: 0.5, value: 3, format: (v) => `${v} µm` }, () => start());
  const line = row.slider("Row of the cut", { min: 1, max: BLOCK, value: BLOCK / 2 }, () => (dirty = true));
  row.button("Paint it again", () => start());
  const pause = row.button("Pause", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Go on";
  });
  const out = readouts(root, {
    share: "Area that really touches",
    bare: "Places without paint",
    paint: "Lost paint",
    metal: "Lost metal",
    way: "Way",
  });

  const drawer = new Textured();
  const top = drawer.layer();
  const [x1, z1] = [(WIDTH * CELL) / 2, (HEIGHT * CELL) / 2];
  top.set(new Float32Array([-x1, 0, -z1, x1, 0, -z1, x1, 0, z1, -x1, 0, z1]), new Float32Array([0, 0, 1, 0, 1, 1, 0, 1]), new Uint32Array([0, 2, 1, 0, 3, 2]));
  const design = poster(WIDTH, HEIGHT);
  const image = new Pixels(WIDTH, HEIGHT);
  const zoomed = new Pixels(BLOCK, BLOCK);
  const metal = rgb(METAL);

  let plate = null;
  let running = true;
  let byHand = false;
  let direction = 1;
  let place = [0, 0];
  let dirty = true;

  function start() {
    plate?.free();
    plate = new DecalWearPlate(rough.value, paint.value, HURRY);
    plate.setLoad(load.value);
    place = Array.from(plate.corner());
    byHand = false;
    direction = 1;
    dirty = true;
  }

  function step(seconds) {
    const last = WIDTH - BLOCK;
    let go = SPEED * Math.min(seconds, 0.05);
    while (go > 0) {
      const part = Math.min(go, direction > 0 ? last - place[0] : place[0]);
      place[0] += direction * part;
      go -= part;
      plate.slideTo(...place.map(Math.round));
      if (place[0] <= 0 || place[0] >= last) direction = -direction;
    }
    dirty = true;
  }

  const middle = () => [(place[0] + BLOCK / 2) * CELL - x1, TALL / 2, (place[1] + BLOCK / 2) * CELL - z1];
  draggable(view, () => [{
    at: middle(),
    reach: 55,
    move: ([x, , z]) => {
      byHand = true;
      place = [(x + x1) / CELL - BLOCK / 2, (z + z1) / CELL - BLOCK / 2].map((v, k) => Math.max(0, Math.min([WIDTH, HEIGHT][k] - BLOCK, v)));
      plate.slideTo(...place.map(Math.round));
      dirty = true;
    },
  }]);

  /** The color of each cell: paint or metal, lighter on slopes that face the light. */
  function paintCells(left, heights) {
    return (i) => {
      const own = design.subarray(4 * i, 4 * i + 3);
      const x = i % WIDTH;
      const slope = (x ? heights[i] - heights[i - 1] : 0) + (i >= WIDTH ? heights[i] - heights[i - WIDTH] : 0);
      const light = Math.max(-0.35, Math.min(0.35, 0.16 * slope));
      const t = Math.min(1, left[i] / 0.25);
      return [0, 1, 2].map((k) => {
        const c = metal[k] + (own[k] - metal[k]) * t;
        return light > 0 ? c + (255 - c) * light : c * (1 + light);
      });
    };
  }

  function drawPlate() {
    view.clear();
    top.picture(image.canvas);
    drawer.draw(view, [{ layer: top, shine: 0.4 }]);
    const side = mix(METAL, colors.stage, 0.25);
    const wall = (a, b, normal) => view.polygon([[...a], [...b], [b[0], -THICK, b[2]], [a[0], -THICK, a[2]]], { fill: view.shade(side, normal), cull: true, lift: -900 });
    wall([x1, 0, z1], [-x1, 0, z1], [0, 0, 1]);
    wall([-x1, 0, z1], [-x1, 0, -z1], [-1, 0, 0]);
    wall([-x1, 0, -z1], [x1, 0, -z1], [0, 0, -1]);
    wall([x1, 0, -z1], [x1, 0, z1], [1, 0, 0]);
    const half = (BLOCK * CELL) / 2;
    view.box(middle(), [half, TALL / 2, half], [1, 0, 0, 0], colors.s1, { alpha: 0.35 });
    // The cut goes through the block at this row.
    const [x, , z] = middle();
    const row = z - half + line.value * CELL;
    view.line([x - half, 0, row], [x + half, 0, row], colors.ink, 1.5, { dash: [5, 4], lift: 100 });
    view.flush();
  }

  function drawLens(colorOf, pressure, corner) {
    zoomed.paint((i) => {
      const at = (corner[1] + Math.floor(i / BLOCK)) * WIDTH + corner[0] + (i % BLOCK);
      return pressure[i] > 0 ? rgb(colors.bad) : colorOf(at);
    });
    lens.clear();
    const { x, y, scale } = zoomed.fit(lens, { margin: 12 });
    const c = lens.context;
    const row = y + (line.value - 0.5) * scale;
    stroke(c, [[x - 6, row], [x + BLOCK * scale + 6, row]], colors.ink, 1.5, { dash: [5, 4] });
    const [long, low] = [10 * scale, y + BLOCK * scale - 8];
    stroke(c, [[x - 24 - long, low], [x - 24, low]], colors.ink, 3);
    letters(c, "0.2 mm", x - 24 - long / 2, low - 13, { size: 12 });
  }

  function drawCut(heights, pressure, corner, block) {
    const [metalAt, topAt] = heights;
    const c = cut.context;
    cut.clear();
    const first = (corner[1] + line.value - 1) * WIDTH + corner[0];
    const rowPressure = pressure.subarray((line.value - 1) * BLOCK, line.value * BLOCK);
    const range = 3.2 * rough.value + paint.value;
    const wide = cut.width / BLOCK;
    const y = (height) => 58 + ((paint.value + 2.4 * rough.value - height) * (cut.height - 78)) / (1.9 * range);
    const ground = cut.height;
    // The block.
    box(c, 0, 0, cut.width, y(block), { fill: fade(colors.s1, 0.28), radius: 0 });
    stroke(c, [[0, y(block)], [cut.width, y(block)]], colors.s1, 2);
    for (let i = 0; i < BLOCK; i++) {
      const [m, t] = [metalAt[first + i], topAt[first + i]];
      const bar = (from, to, color) => {
        c.fillStyle = color;
        c.fillRect(i * wide, y(to), wide + 0.6, Math.max(0, y(from) - y(to)));
      };
      c.fillStyle = METAL;
      c.fillRect(i * wide, y(m), wide + 0.6, ground - y(m));
      const own = design.subarray(4 * (first + i), 4 * (first + i) + 3);
      if (t > m) bar(m, t, `rgb(${own.join()})`);
      if (rowPressure[i] > 0) {
        c.fillStyle = colors.bad;
        c.fillRect(i * wide, y(t) - 2.5, wide + 0.6, 5);
        stroke(c, [[(i + 0.5) * wide, y(t) - 34], [(i + 0.5) * wide, y(t) - 7]], colors.bad, 2, { arrow: true });
      }
    }
    letters(c, "Block", 12, 18, { align: "left", color: colors.s1 });
    letters(c, "Metal", 12, cut.height - 14, { align: "left", color: "#22272e" });
    const larger = Math.round((y(0) - y(1)) / (wide / (1000 * CELL)));
    letters(c, `Heights are ${larger} times enlarged`, cut.width - 12, cut.height - 14, { size: 12, align: "right", color: "#22272e", weight: 500 });
  }

  function draw() {
    const [left, metalAt, topAt, pressure] = [plate.paint(), plate.metal(), plate.top(), plate.pressure()];
    const corner = plate.corner();
    const [block, share, bare, lostPaint, lostMetal, , way] = plate.numbers();
    const colorOf = paintCells(left, topAt);
    image.paint(colorOf);
    drawPlate();
    drawLens(colorOf, pressure, corner);
    drawCut([metalAt, topAt], pressure, corner, block);
    // One cubic millimeter is a billion cubic micrometers.
    const volume = (v) => `${digits(1e3 * v, 3)} × 10⁻³ mm³`;
    out.set({
      share: `${digits(100 * share, 2)} %`,
      bare: percent(bare),
      paint: volume(lostPaint),
      metal: volume(lostMetal),
      way: `${digits(way / 1000, 3)} m`,
    });
    say(way === 0
      ? "The block rests on the highest peaks. Drag it over the plate, or let it go on by itself."
      : lostMetal > 0
        ? "The peaks are bare, and now the metal wears as well. The valleys still have their paint."
        : "The red places carry the whole load, so only they lose paint. The valleys keep theirs.");
    dirty = false;
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running && !byHand) step(dt);
      if (dirty || view.dirty || lens.dirty || cut.dirty) {
        view.dirty = lens.dirty = cut.dirty = false;
        draw();
      }
    },
  };
}

/** The printed picture, one pixel per cell. */
function poster(width, height) {
  const canvas = h("canvas", { width, height });
  const c = canvas.getContext("2d", { willReadFrequently: true });
  c.fillStyle = "#f2b824";
  c.fillRect(0, 0, width, height);
  c.save();
  c.beginPath();
  c.rect(0, 0, width, 18);
  c.rect(0, height - 18, width, 18);
  c.clip();
  c.fillStyle = "#20242b";
  for (let x = -20; x < width + 20; x += 24) {
    c.beginPath();
    c.moveTo(x, height);
    c.lineTo(x + 12, height);
    c.lineTo(x + 12 + height / 5, 0);
    c.lineTo(x + height / 5, 0);
    c.fill();
  }
  c.restore();
  c.fillStyle = "#c22f2f";
  c.beginPath();
  c.arc(46, height / 2, 27, 0, 7);
  c.fill();
  c.fillStyle = "#ffffff";
  c.beginPath();
  for (let i = 0; i < 10; i++) {
    const [r, a] = [i % 2 ? 9 : 22, (i * Math.PI) / 5 - Math.PI / 2];
    c.lineTo(46 + r * Math.cos(a), height / 2 + r * Math.sin(a));
  }
  c.fill();
  c.fillStyle = "#20242b";
  c.textBaseline = "middle";
  c.font = "800 34px system-ui, sans-serif";
  c.fillText("MICRO", 86, height / 2 - 15, width - 96);
  c.font = "600 20px system-ui, sans-serif";
  c.fillText("contact", 88, height / 2 + 19, width - 96);
  return c.getImageData(0, 0, width, height).data;
}
