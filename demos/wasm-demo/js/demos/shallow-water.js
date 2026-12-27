// Water in a landscape: a dam that breaks, a wave that hits an island, and a river.

import { View, colors, fade, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Terrain } from "../terrain.js";

const [COLUMNS, ROWS, SPACING] = [128, 96, 2];
const [WIDTH, LENGTH] = [COLUMNS * SPACING, ROWS * SPACING];
/** Heights look this many times larger than they are. */
const TALL = 1.6;
const GRAVITY = 9.81;
/** Steps in one picture. A slower computer shows slower water. */
const MOST = 8;
const HOUSE = [0.78, 0.33, 0.24, 1];
const CONCRETE = [0.72, 0.72, 0.74, 1];
const EARTH = [0.5, 0.42, 0.34, 1];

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
    sea: 0,
    ground: (x, z) => 11 - 0.036 * x + 24 * (1 - Math.exp(-(((z - bend(x)) / 52) ** 2))) + rough(x, z),
    wall: (x) => (x > 82 && x < 91 ? 19 : null),
    houses: [[150, 0], [158, 14], [166, -13], [172, 4], [184, 18], [186, -6], [198, 6], [206, -14], [212, 14]].map(([x, z]) => [x, bend(x) + z]),
    sides: ["wall", "open", "wall", "wall"],
    say: "The lake is held by a dam. Break it, and look how the front runs down the valley, splits at the houses and piles up in front of them.",
  },
  island: {
    name: "A wave hits an island",
    button: "Send a wave",
    slider: ["Height of the wave", { min: 0.5, max: 6, step: 0.5, value: 3, format: (v) => `${v} m` }],
    roughness: 0.02,
    sea: 0,
    ground: (x, z) => -14 + 20 * hill(x, z, 150, 96, 52) + 9 * hill(x, z, 146, 90, 20) + 0.5 * rough(x, z),
    houses: [[176, 96], [172, 108], [174, 84], [164, 118], [166, 74]],
    sides: ["open", "open", "open", "open"],
    say: "A wave gets slower in shallow water. So it bends around the island, and both halves meet behind it, where the houses are.",
  },
  river: {
    name: "A river",
    button: null,
    slider: ["Water from the source", { min: 0, max: 500, step: 20, value: 140, format: (v) => `${v} m³/s` }],
    roughness: 0.03,
    sea: 0,
    ground: (x, z) => 9.5 - 0.022 * x + 16 * (1 - Math.exp(-(((z - LENGTH / 2) / 92) ** 4))) - 5 * Math.exp(-(((z - loop(x)) / 12) ** 2)) + 0.5 * rough(x, z),
    houses: [[60, 84], [70, 74], [104, 116], [114, 122], [196, 78], [206, 72]],
    sides: ["wall", "open", "wall", "wall"],
    say: "Build a wall across the river, and a lake grows behind it until the water finds a way around.",
  },
};

export function mount(root, { ShallowLab }) {
  const kind = choice(root, "Landscape", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "dam", () => start());
  const canvas = stage(root, "A landscape with water, from above. The pointer pours water, builds walls or digs. Drag beside the land to turn the view.", "tall");
  const tool = choice(root, "What the pointer does", [["pour", "Pour water"], ["wall", "Build a wall"], ["dig", "Dig"], ["turn", "Turn the view"]], "pour");
  const bar = controls(root);
  const sliders = Object.fromEntries(Object.entries(SCENES).map(([id, { slider }]) => [id, bar.slider(...slider, () => id === "river" || start())]));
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

  const view = new View(canvas, { target: [WIDTH / 2, 4, LENGTH / 2 + 6], fit: [142, 98], yaw: 0.45, pitch: 0.7 });
  const terrain = new Terrain(view, { columns: COLUMNS, rows: ROWS, spacing: SPACING, tall: TALL, floor: -22 });
  const watch = new Stopwatch();
  let lab = null;
  let picture = null;
  let hand = null;
  /** Where the pointer was since the last picture. */
  let way = [];
  let clock = 0;
  let source = [];

  const middle = (i) => (i + 0.5) * SPACING;
  const field = (f) => {
    const out = new Float64Array(COLUMNS * ROWS);
    for (let j = 0; j < ROWS; j++) for (let i = 0; i < COLUMNS; i++) out[j * COLUMNS + i] = f(middle(i), middle(j));
    return out;
  };

  /** The ground with houses, and with the wall of the dam if it stands. */
  function build(scene, whole) {
    const ground = field(scene.ground);
    terrain.paint.clear();
    if (scene.wall && whole) {
      for (let k = 0; k < ground.length; k++) {
        const top = scene.wall(middle(k % COLUMNS));
        if (top !== null && top > ground[k]) {
          ground[k] = top;
          terrain.paint.set(k, CONCRETE);
        }
      }
    }
    for (const [x, z] of scene.houses) {
      const [i, j] = [Math.floor(x / SPACING), Math.floor(z / SPACING)];
      const base = ground[j * COLUMNS + i];
      for (let dj = 0; dj < 4; dj++) {
        for (let di = 0; di < 3; di++) {
          const k = (j + dj) * COLUMNS + i + di;
          ground[k] = base + 5;
          terrain.paint.set(k, HOUSE);
        }
      }
    }
    return ground;
  }

  function start() {
    const scene = SCENES[kind.value];
    lab?.free();
    const ground = build(scene, true);
    lab = new ShallowLab(ground, COLUMNS, SPACING);
    lab.set(scene.roughness, true, true);
    scene.sides.forEach((side, k) => lab.side(k, side, 0));
    source = [];
    if (kind.value === "dam") {
      const level = sliders.dam.value;
      lab.setWater(ground.map((z, k) => (middle(k % COLUMNS) < 86 ? Math.max(0, level - z) : 0)), new Float64Array(ground.length));
    } else if (kind.value === "island") {
      lab.fill(0);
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
    picture = { grounds: lab.grounds(), levels: lab.levels(), depths: lab.depths(), froudes: lab.froudes() };
    view.dirty = true;
  }

  canvas.addEventListener("pointerdown", (e) => {
    if (tool.value === "turn") return;
    const place = terrain.under(e, picture.levels);
    if (!place) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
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

  const REACH = { pour: 9, wall: 6, dig: 7 };

  function useHand(dt) {
    const [from, ...rest] = way;
    way = [hand];
    if (tool.value === "pour") {
      lab.pour(...hand, REACH.pour, 260 * dt);
      return;
    }
    const up = tool.value === "wall";
    const radius = REACH[tool.value];
    const change = (x, z, height) => {
      const cell = Math.floor(z / SPACING) * COLUMNS + Math.floor(x / SPACING);
      const now = picture.grounds[cell];
      if (up ? now > 26 : now < -20) return;
      for (const k of lab.raise(x, z, radius, height)) terrain.paint.set(k, EARTH);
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
  }

  function draw() {
    view.clear();
    const scene = SCENES[kind.value];
    terrain.draw(picture, { sea: scene.sea, high: 26, warm: show.checked ? colors.s2 : null, dirt: mix(colors.shape, "#6b5a4a", 0.6) });
    if (hand) {
      const r = REACH[tool.value];
      const cell = (x, z) => Math.max(0, Math.min(ROWS - 1, Math.floor(z / SPACING))) * COLUMNS + Math.max(0, Math.min(COLUMNS - 1, Math.floor(x / SPACING)));
      const points = Array.from({ length: 33 }, (_, i) => {
        const [x, z] = [hand[0] + r * Math.cos((i * Math.PI) / 16), hand[1] + r * Math.sin((i * Math.PI) / 16)];
        const k = cell(x, z);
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
        if (source.length && sliders.river.value) lab.pour(...source, 7, sliders.river.value * time);
        clock += lab.advance(time, MOST);
      });
      look();
      draw();
      numbers.set({
        volume: `${Math.round(lab.volume).toLocaleString("en-US")} m³`, wet: `${(100 * lab.wet).toFixed(0)}%`,
        fastest: lab.fastest < 0.01 ? "calm" : `${digits(lab.fastest, 2)} m/s`, clock: `${clock.toFixed(0)} s`, time: `${digits(watch.value, 2)} ms`,
      });
      view.dirty = false;
    },
  };
}
