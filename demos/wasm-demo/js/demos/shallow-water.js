// Water in a landscape: a dam that breaks, a wave that hits an island, and a river.

import { View, colors, fade } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Shapes, Terrain } from "../terrain.js";

const [COLUMNS, ROWS, SPACING] = [128, 96, 2];
const [WIDTH, LENGTH] = [COLUMNS * SPACING, ROWS * SPACING];
/** Heights look this many times larger than they are. */
const TALL = 1.6;
const GRAVITY = 9.81;
/** Steps in one picture. A slower computer shows slower water. */
const MOST = 8;
/** Meters: a house along x and z, and its walls and roof. It fills 3 by 4 cells. */
const HOUSE = [6, 8, 4, 6.4];
const PLASTER = [[0.93, 0.89, 0.8, 1], [0.86, 0.8, 0.7, 1], [0.9, 0.84, 0.76, 1]];
const ROOFS = [[0.68, 0.25, 0.17, 1], [0.58, 0.22, 0.16, 1], [0.44, 0.31, 0.27, 1]];
const [CONCRETE, TRUNK] = [[0.7, 0.71, 0.72, 1], [0.36, 0.26, 0.18, 1]];
const LEAVES = [[0.2, 0.36, 0.16, 1], [0.26, 0.42, 0.17, 1], [0.16, 0.31, 0.18, 1]];
const SPRAY = [0.62, 0.84, 0.95, 0.8];
/** A ball of water: its radius, and the height from which it falls. */
const [BALL, FALL] = [7, 46];

const hill = (x, z, cx, cz, r) => Math.exp(-((x - cx) ** 2 + (z - cz) ** 2) / (r * r));
const rough = (x, z) => 0.35 * Math.sin(x / 7 + Math.sin(z / 11)) * Math.sin(z / 9 + 1.7) + 0.6 * Math.sin(x / 23 + z / 31);
/** The middle of the valley and of the river. */
const bend = (x) => LENGTH / 2 + 15 * Math.sin(x / 42);
const loop = (x) => LENGTH / 2 + 32 * Math.sin(x / 36);

const SCENES = {
  dam: {
    name: "A dam breaks",
    button: "Break the dam",
    slider: ["Height of the lake", { min: 10, max: 18, step: 0.5, value: 17, format: (v) => `${v} m` }],
    roughness: 0.035,
    trees: [150, (x, z) => Math.abs(z - bend(x)) > 27 && x > 60],
    ground: (x, z) => 11 - 0.036 * x + 24 * (1 - Math.exp(-(((z - bend(x)) / 52) ** 2))) + rough(x, z),
    wall: [82, 91, 19],
    houses: [[150, 0], [158, 14], [166, -13], [172, 4], [184, 18], [186, -6], [198, 6], [206, -14], [212, 14]].map(([x, z]) => [x, bend(x) + z]),
    look: { yaw: 0.45, pitch: 0.62, target: [WIDTH / 2, 9, LENGTH / 2], fit: [134, 100] },
    sides: ["wall", "open", "wall", "wall"],
    say: "The lake is held by a dam. Break it, and look how the front runs down the valley, splits at the houses and piles up in front of them.",
  },
  island: {
    name: "A wave hits an island",
    button: "Send a wave",
    slider: ["Height of the wave", { min: 0.5, max: 6, step: 0.5, value: 3, format: (v) => `${v} m` }],
    roughness: 0.02,
    sea: 0,
    trees: [90, (x, z) => hill(x, z, 150, 96, 34) > 0.35],
    ground: (x, z) => -14 + 20 * hill(x, z, 150, 96, 52) + 9 * hill(x, z, 146, 90, 20) + 0.5 * rough(x, z),
    houses: [[176, 96], [172, 108], [174, 84], [164, 118], [166, 74]],
    look: { yaw: -0.35, pitch: 0.6, target: [WIDTH / 2, -2, LENGTH / 2 + 4], fit: [138, 88] },
    sides: ["open", "open", "open", "open"],
    say: "A wave gets slower in shallow water. So it bends around the island, and both halves meet behind it, where the houses are.",
  },
  river: {
    name: "A river",
    button: null,
    slider: ["Water from the source", { min: 0, max: 500, step: 20, value: 140, format: (v) => `${v} m³/s` }],
    roughness: 0.03,
    trees: [170, (x, z) => Math.abs(z - loop(x)) > 19],
    ground: (x, z) => 9.5 - 0.022 * x + 16 * (1 - Math.exp(-(((z - LENGTH / 2) / 92) ** 4))) - 5 * Math.exp(-(((z - loop(x)) / 12) ** 2)) + 0.5 * rough(x, z),
    houses: [[60, 84], [70, 74], [104, 116], [114, 122], [196, 78], [206, 72]],
    sides: ["wall", "open", "wall", "wall"],
    look: { yaw: 0.35, pitch: 0.72, target: [WIDTH / 2, 6, LENGTH / 2 + 4], fit: [132, 88] },
    say: "Build a wall across the river, and a lake grows behind it until the water finds a way around.",
  },
  own: {
    name: "Your own land",
    button: "Let it rain",
    slider: ["Rain", { min: 5, max: 100, step: 5, value: 30, format: (v) => `${v} cm` }],
    roughness: 0.025,
    trees: [60, (x, z) => 1 - hill(x, z, 128, 96, 62) > 0.55],
    ground: (x, z) => 2 + 13 * (1 - hill(x, z, 128, 96, 78)) - 4 * hill(x, z, 128, 96, 34) + 1.2 * rough(x, z),
    houses: [],
    look: { yaw: 0.5, pitch: 0.7, target: [WIDTH / 2, 5, LENGTH / 2 + 2], fit: [134, 90] },
    sides: ["wall", "wall", "wall", "wall"],
    say: "A bowl with a pond. Raise mountains, dig canyons, drop water into it, and see where it goes.",
  },
};

export function mount(root, { ShallowLab }) {
  const kind = choice(root, "Landscape", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "dam", () => start());
  const canvas = stage(root, "A landscape with water, from above. The pointer pours water, builds walls or digs. Drag beside the land to turn the view.", "tall");
  const tool = choice(root, "What the pointer does", [["pour", "Pour water"], ["drop", "Drop a ball of water"], ["wall", "Build a wall"], ["dig", "Dig"], ["turn", "Turn the view"]], "pour");
  const bar = controls(root);
  const sliders = Object.fromEntries(Object.entries(SCENES).map(([id, { slider }]) => [id, bar.slider(...slider, () => id === "river" || start())]));
  const brush = bar.slider("Size of the brush", { min: 4, max: 24, value: 8, format: (v) => `${v} m` });
  const pace = bar.slider("Speed", { min: 1, max: 6, step: 0.5, value: 3, format: (v) => (v === 1 ? "real time" : `${v} times faster`) });
  const show = bar.toggle("Mark water that is faster than its waves", false, () => {
    marks.hidden = !show.checked;
    view.dirty = true;
  });
  const act = bar.button("", () => event());
  bar.button("Start again", () => start());
  const say = caption(root);
  const marks = h("div");
  legend(marks, [["s2", "Faster than its waves"]]);
  marks.hidden = true;
  root.append(marks);
  const numbers = readouts(root, { volume: "Water", wet: "Covered with water", fastest: "Fastest water", clock: "Time", time: "Computing time for a picture" });
  root.append(h("p", { class: "units" }, `${WIDTH} by ${LENGTH} meters with ${(COLUMNS * ROWS).toLocaleString("en-US")} cells of 2 by 2 meters. All heights look ${TALL} times larger than they are.`));

  const view = new View(canvas, SCENES.dam.look);
  const terrain = new Terrain(view, { columns: COLUMNS, rows: ROWS, spacing: SPACING, tall: TALL });
  const watch = new Stopwatch();
  let lab = null;
  let picture = null;
  let hand = null;
  /** Where the pointer was since the last picture. */
  let way = [];
  let clock = 0;
  let source = [];
  /** Balls of water in the air: place, height above the ground and speed. */
  let balls = [];
  let trees = [];
  let seconds = 0;
  let standing = true;
  let shown = null;

  const middle = (i) => (i + 0.5) * SPACING;
  const field = (f) => {
    const out = new Float64Array(COLUMNS * ROWS);
    for (let j = 0; j < ROWS; j++) for (let i = 0; i < COLUMNS; i++) out[j * COLUMNS + i] = f(middle(i), middle(j));
    return out;
  };

  /** The ground with houses, and with the wall of the dam if it stands. */
  function build(scene, whole) {
    const ground = field(scene.ground);
    const bare = ground.slice();
    if (scene.wall && whole) {
      const [from, to, top] = scene.wall;
      ground.forEach((height, k) => middle(k % COLUMNS) > from && middle(k % COLUMNS) < to && (ground[k] = Math.max(height, top)));
    }
    for (const [x, z] of scene.houses) {
      const [i, j] = [Math.floor(x / SPACING), Math.floor(z / SPACING)];
      const base = ground[j * COLUMNS + i];
      for (let dj = 0; dj < 4; dj++) for (let di = 0; di < 3; di++) ground[(j + dj) * COLUMNS + i + di] = base + HOUSE[2];
    }
    terrain.things = Float32Array.from(ground, (height, k) => height - bare[k]);
    return ground;
  }

  /** Trees on grass, where there is no house and the scene wants them. */
  function plant(scene) {
    let seed = 7;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const [count, good] = scene.trees;
    trees = [];
    for (let tries = 0; trees.length < count && tries < 9000; tries++) {
      const [x, z] = [3 + random() * (WIDTH - 6), 3 + random() * (LENGTH - 6)];
      // In groups, as in a real landscape.
      const near = Math.sin(x / 13 + 2 * Math.sin(z / 17)) + Math.sin(z / 11 + 1.3 * Math.sin(x / 19));
      if (!good(x, z) || near + 0.9 * random() < 0.75) continue;
      if (scene.houses.some(([a, b]) => Math.hypot(x - a - 3, z - b - 4) < 9)) continue;
      if (scene.sea !== undefined && scene.ground(x, z) < scene.sea + 2.8) continue;
      trees.push([x, z, 0.75 + 0.6 * random(), LEAVES[Math.floor(3 * random())]]);
    }
  }

  /** Houses, trees and the dam. They stand on the ground, also when it moves. */
  function furnish() {
    const scene = SCENES[kind.value];
    const shapes = new Shapes();
    const height = (x, z) => TALL * terrain.bare[terrain.cell(x, z)];
    scene.houses.forEach(([x, z], i) => {
      const [u, v] = [Math.floor(x / SPACING) * SPACING, Math.floor(z / SPACING) * SPACING];
      const [wide, deep, walls, ridge] = HOUSE;
      const y = height(u + wide / 2, v + deep / 2);
      shapes.house([u + 0.5, y, v + 0.5], [u + wide - 0.5, y + TALL * walls, v + deep - 0.5], y + TALL * ridge, false, PLASTER[i % 3], ROOFS[(i * 2) % 3]);
    });
    if (scene.wall && standing) {
      const [from, to, top] = scene.wall;
      shapes.box([from + 1.5, TALL * terrain.floor, 4], [to - 0.5, TALL * top, LENGTH - 4], CONCRETE);
      shapes.box([from + 1, TALL * top, 4], [from + 2, TALL * top + 1.6, LENGTH - 4], CONCRETE);
      shapes.box([to - 1, TALL * top, 4], [to, TALL * top + 1.6, LENGTH - 4], CONCRETE);
    }
    for (const [x, z, size, color] of trees) {
      if (terrain.moved[terrain.cell(x, z)] > 0.3) continue;
      const at = [x, height(x, z) - 0.4, z];
      shapes.turned(at, [[0, 0.35 * size], [2.2 * size, 0.25 * size]], 5, TRUNK);
      shapes.turned(at, [[1.6 * size, 0], [1.7 * size, 2.1 * size], [4.6 * size, 1.1 * size]], 7, color);
      shapes.turned(at, [[4 * size, 1.6 * size], [8.2 * size, 0]], 7, color);
    }
    terrain.fillThings("things", shapes);
  }

  /** The ground has changed, so its light and all things on it change too. */
  function relight() {
    terrain.setGround(lab.grounds());
    furnish();
  }

  function start() {
    const scene = SCENES[kind.value];
    lab?.free();
    standing = true;
    const ground = build(scene, true);
    lab = new ShallowLab(ground, COLUMNS, SPACING);
    for (const field of [terrain.moved, terrain.wet, terrain.foam]) field.fill(0);
    terrain.floor = Infinity;
    balls = [];
    plant(scene);
    if (shown !== kind.value) {
      Object.assign(view, scene.look);
      view.resize();
      shown = kind.value;
    }
    lab.set(scene.roughness, true, true);
    scene.sides.forEach((side, k) => lab.side(k, side, 0));
    source = [];
    if (kind.value === "dam") {
      const level = sliders.dam.value;
      lab.setWater(ground.map((z, k) => (middle(k % COLUMNS) < 86 ? Math.max(0, level - z) : 0)), new Float64Array(ground.length));
    } else if (kind.value === "island") {
      lab.fill(0);
    } else if (kind.value === "own") {
      lab.fill(2.5);
    } else {
      source = [8, loop(8)];
      // Some water in the bed, so that nobody has to wait for the river.
      const bed = (x) => 9.5 - 0.022 * x - 5 + 1.9;
      lab.setWater(ground.map((z, k) => Math.max(0, bed(middle(k % COLUMNS)) - z)), new Float64Array(ground.length).fill(1.5));
    }
    clock = 0;
    act.hidden = !scene.button;
    act.textContent = scene.button ?? "";
    act.disabled = false;
    for (const [id, slider] of Object.entries(sliders)) slider.input.parentElement.hidden = id !== kind.value;
    say(scene.say);
    relight();
    look();
  }

  function event() {
    const scene = SCENES[kind.value];
    if (kind.value === "dam") {
      const now = lab.grounds();
      const [before, after] = [build(scene, true), build(scene, false)];
      // What the reader built stays.
      lab.setGround(Float64Array.from(now, (z, k) => z + after[k] - before[k]));
      act.disabled = true;
      standing = false;
      relight();
    } else if (kind.value === "own") {
      const deep = sliders.own.value / 100;
      const depths = lab.depths();
      lab.setWater(Float64Array.from(depths, (d) => d + deep), new Float64Array(depths.length));
    } else {
      // A band of high water at the left side, with the speed that lets it run to the right only.
      const height = sliders.island.value;
      const [depths, speeds, grounds] = [lab.depths(), lab.speeds(), lab.grounds()];
      const [depth, speed] = [Float64Array.from(depths), Float64Array.from(speeds)];
      for (let k = 0; k < depth.length; k++) {
        const x = middle(k % COLUMNS);
        if (x > 56 || grounds[k] > -5) continue;
        const more = height * Math.sin((Math.PI * x) / 56) ** 2;
        speed[k] += 2 * (Math.sqrt(GRAVITY * (depth[k] + more)) - Math.sqrt(GRAVITY * depth[k]));
        depth[k] += more;
      }
      lab.setWater(depth, speed);
    }
    look();
  }

  function look() {
    picture = { grounds: lab.grounds(), levels: lab.levels(), depths: lab.depths(), flows: lab.flows() };
    view.dirty = true;
  }

  canvas.addEventListener("pointerdown", (e) => {
    if (tool.value === "turn") return;
    const place = terrain.under(e, picture.levels);
    if (!place) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    if (tool.value === "drop") {
      const cell = terrain.cell(...place);
      balls.push({ place, height: FALL, fall: 0, level: Math.max(picture.levels[cell], picture.grounds[cell]) });
      view.busy = false;
      return;
    }
    hand = place;
    way = [place];
  });
  canvas.addEventListener("pointermove", (e) => {
    const place = hand && terrain.under(e, picture.levels);
    if (place) {
      hand = place;
      way.push(place);
    }
    if (!hand) canvas.style.cursor = tool.value !== "turn" && terrain.under(e, picture.levels) ? "crosshair" : "";
  });
  for (const name of ["pointerup", "pointercancel"]) {
    canvas.addEventListener(name, () => {
      view.busy = false;
      hand = null;
      view.dirty = true;
    });
  }

  function useHand(dt) {
    const [from, ...rest] = way;
    way = [hand];
    const radius = brush.value;
    if (tool.value === "pour") {
      lab.pour(...hand, radius, 3.2 * radius * radius * dt);
      return;
    }
    const up = tool.value === "wall";
    const change = (x, z, height) => {
      const cell = Math.floor(z / SPACING) * COLUMNS + Math.floor(x / SPACING);
      const now = picture.grounds[cell];
      if (up ? now > 26 : now < -20) return;
      for (const k of lab.raise(x, z, radius, height)) terrain.moved[k] = Math.min(1, terrain.moved[k] + 0.12 * Math.abs(height) + 0.05);
    };
    change(...hand, (up ? 14 : -10) * dt);
    // A fast pointer jumps, but the wall should not have holes.
    let last = from;
    for (const next of rest) {
      const far = Math.hypot(next[0] - last[0], next[1] - last[1]);
      const count = Math.ceil(far / 2);
      for (let i = 1; i <= count; i++) {
        change(last[0] + ((next[0] - last[0]) * i) / count, last[1] + ((next[1] - last[1]) * i) / count, ((up ? 1.6 : -1.1) * far) / count);
      }
      last = next;
    }
    relight();
  }

  /** Balls fall as fast as the water runs, and a stream comes from the pointer. */
  function inTheAir(time) {
    const shapes = new Shapes();
    for (const ball of balls) {
      ball.fall += GRAVITY * time;
      ball.height -= ball.fall * time;
      const y = TALL * ball.level + ball.height;
      // Air pulls it a bit apart.
      const [wide, tall] = [BALL * (1 - 0.004 * ball.fall), BALL * (1 + 0.012 * ball.fall)];
      const rings = Array.from({ length: 11 }, (_, i) => [tall * Math.sin((i / 10 - 0.5) * Math.PI), wide * Math.cos((i / 10 - 0.5) * Math.PI)]);
      if (ball.height > 0) shapes.turned([ball.place[0], y, ball.place[1]], rings, 18, SPRAY);
      else lab.pour(...ball.place, 1.3 * BALL, (4 / 3) * Math.PI * BALL ** 3);
    }
    balls = balls.filter((ball) => ball.height > 0);
    if (hand && tool.value === "pour") {
      const cell = terrain.cell(...hand);
      const low = TALL * Math.max(picture.levels[cell], picture.grounds[cell]) - 1;
      const thick = 0.16 * brush.value;
      const rings = Array.from({ length: 13 }, (_, i) => {
        const t = i / 12;
        return [44 * t, thick * (1.35 - 0.6 * (1 - t) ** 2 + 0.16 * Math.sin(24 * t + 19 * seconds)) * (i ? 1 : 1.5)];
      });
      shapes.turned([hand[0], low, hand[1]], rings, 14, SPRAY);
    }
    terrain.fillThings("extra", shapes);
  }

  function draw() {
    view.clear();
    terrain.draw(picture, { sea: SCENES[kind.value].sea, warm: show.checked ? colors.s2 : null, time: seconds });
    if (hand) {
      const r = brush.value;
      const points = Array.from({ length: 33 }, (_, i) => {
        const [x, z] = [hand[0] + r * Math.cos((i * Math.PI) / 16), hand[1] + r * Math.sin((i * Math.PI) / 16)];
        const k = terrain.cell(x, z);
        return [x, TALL * Math.max(picture.levels[k], picture.grounds[k]) + 0.4, z];
      });
      points.slice(1).forEach((p, i) => view.line(points[i], p, fade(colors.ink, 0.8), 2, { lift: 1e6 }));
    }
    view.flush();
  }

  start();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      watch.run(() => {
        if (hand) useHand(dt);
        const time = pace.value * dt;
        inTheAir(time);
        if (source.length && sliders.river.value) lab.pour(...source, 7, sliders.river.value * time);
        clock += lab.advance(time, MOST);
        look();
        terrain.foams(picture, time);
      });
      seconds += dt;
      draw();
      numbers.set({
        volume: `${Math.round(lab.volume).toLocaleString("en-US")} m³`, wet: `${(100 * lab.wet).toFixed(0)}%`,
        fastest: lab.fastest < 0.01 ? "calm" : `${digits(lab.fastest, 2)} m/s`, clock: `${clock.toFixed(0)} s`, time: `${digits(watch.value, 2)} ms`,
      });
      view.dirty = false;
    },
  };
}
