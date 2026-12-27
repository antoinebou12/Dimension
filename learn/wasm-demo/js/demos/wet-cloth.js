// The same cup of water falls on a cotton towel and on a raincoat. One takes it in, the other holds
// it like a bowl.

import { View, colors, draggable, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { Stopwatch, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { COTTON, ClothSkin } from "../cloth-skin.js";
import { DropSkin } from "../drop-skin.js";

const [SIZE, SPACING, DENSITY, DROP] = [25, 0.015, 0.4, 0.01];
const [HEIGHT, TIGHT, DEPTH] = [0.34, 0.88, 0.05];
/** Half of the width of a tray, and the place of each cloth. */
const [TRAY, LEFT, RIGHT] = [0.185, -0.21, 0.21];
const FRAME = 1 / 60;
/** 200 drops of a gram are a cup. */
const [CUP, PER_FRAME, MOST] = [200, 4, 400];
const gram = (kg) => `${digits(1000 * kg, 3)} g`;

export function mount(root, { WetLab }) {
  const canvas = stage(root, "A cotton towel and a raincoat hang by their corners in 3D. Pull one of them, or drag beside them to turn the view.", "tall");
  legend(root, [["s2", "Cotton, darker where it is wet"], ["s3", "Raincoat"], ["s1", "Water"]]);
  const say = caption(root);
  const bar = controls(root);
  const holds = bar.slider("The cotton holds", { min: 0.5, max: 8, step: 0.5, value: 4, format: (v) => `${v} times its weight` }, () => settings());
  const spreads = bar.slider("Water spreads in it with", { min: 0, max: 20, value: 6, format: (v) => `${v} cm²/s` }, () => settings());
  const seeps = bar.slider("Goes through full cotton", { min: 0, max: 100, step: 5, value: 10, format: (v) => `${v} % in a second` }, () => settings());
  bar.button("Pour a cup", () => pour());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { cotton: "Water in the cotton", most: "It can hold", full: "It is full to", weight: "The towel weighs", coat: "Water in the raincoat", all: "All water on the left", time: "Computing time for a picture" });
  const chart = lineChart(root, { title: "Where the water on the left is", x: "Seconds", y: "Water in grams" });
  const view = new View(canvas, { target: [0, 0.19, 0], fit: [0.46, 0.27], yaw: 0.35, pitch: 0.42 });
  const solids = new Solids(view);
  const watch = new Stopwatch();
  const lanes = [
    { x: LEFT, cotton: true },
    { x: RIGHT, cotton: false },
  ];
  let poured = 0;
  let waiting = 0;
  let time = 0;
  let frames = 0;
  let held = null;
  /** Whether the reader has lifted the raincoat. */
  let tipped = false;
  let history = [];

  function settings() {
    lanes[0].lab.setFabric(holds.value, spreads.value * 1e-4, 4e-3, seeps.value / 100);
    lanes[1].lab.setFabric(0, 0, 0, 0);
  }

  function restart() {
    for (const lane of lanes) {
      lane.lab?.free();
      if (lane.skin) solids.free(lane.skin);
      const lab = new WetLab(SIZE, SIZE, SPACING, DENSITY, DROP, HEIGHT, false);
      lab.hang(SIZE, TIGHT, DEPTH);
      lab.setRoom(0.2, 5, TRAY);
      lane.lab = lab;
      lane.skin = new ClothSkin(lab.triangles(), lab.positions());
      lane.drops ??= new DropSkin(0.55 * DROP);
    }
    [poured, waiting, time, frames, held, tipped, history] = [0, 0, 0, 0, null, false, []];
    watch.value = 0;
    settings();
    // Without water, the sheets come to rest first.
    for (const { lab } of lanes) for (let i = 0; i < 40; i++) lab.step(FRAME);
    pour();
  }

  function pour() {
    waiting = Math.min(waiting + CUP, MOST - poured);
  }

  draggable(view, () => lanes.flatMap((lane) => {
    const positions = lane.lab.positions();
    return Array.from({ length: positions.length / 3 }, (_, i) => ({
      at: [positions[3 * i] + lane.x, positions[3 * i + 1], positions[3 * i + 2]],
      reach: 20,
      move: (place) => {
        held = lane;
        if (lane === lanes[1]) tipped = true;
        const [x, z] = [place[0] - lane.x, place[2]].map((v) => Math.max(-TRAY, Math.min(TRAY, v)));
        lane.lab.grab(i, 0.03, x, Math.max(place[1], 0.02), z);
      },
    }));
  }));
  const letGo = () => {
    held?.lab.release();
    held = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function step() {
    const count = Math.min(waiting, PER_FRAME);
    for (const { lab } of lanes) {
      if (count) lab.pour(0.02, HEIGHT + 0.07, 0.015, 0.02, 0.8, count);
      lab.step(FRAME);
    }
    waiting -= count;
    poured += count;
    time += FRAME;
  }

  function draw() {
    view.clear();
    view.floor(0.6, 0.1);
    const items = lanes.flatMap(({ x, cotton, skin, drops }) => [
      { mesh: skin, place: [x, 0, 0], ...(cotton ? COTTON() : { color: colors.s3, core: mix(colors.s3, colors.stage, 0.45) }) },
      { mesh: drops, place: [x, 0, 0], color: colors.s1 },
    ]);
    solids.draw(items, { shadows: true });
    const corner = 0.5 * TIGHT * SPACING * (SIZE - 1);
    for (const { x } of lanes) {
      view.wireBox([x - TRAY, 0, -TRAY], [x + TRAY, 0.03, TRAY], colors.shape, 1.5, { lift: -50 });
      for (const [a, b] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
        const [px, pz] = [x + a * corner, b * corner];
        view.line([px, 0, pz], [px, HEIGHT, pz], colors.shape, 2.5, { lift: b < 0 ? -40 : 0 });
        view.dot([px, HEIGHT, pz], 3.5, colors.shape);
      }
    }
    view.flush();
  }

  function report() {
    const [cotton, coat] = lanes.map((lane) => lane.lab);
    const inside = cotton.absorbedWater();
    const most = holds.value * cotton.dryMass();
    if (time < 60) {
      history.push([Number(time.toFixed(2)), 1000 * inside, 1000 * cotton.freeWater()]);
      const line = (name, color, k) => ({ name, color, points: history.map((h) => [h[0], h[k]]) });
      const limit = { name: "Limit", color: "muted", quiet: true, points: [[0, 1000 * most], [Number(time.toFixed(2)), 1000 * most]] };
      chart.update({ series: [line("Cotton", "s2", 1), line("Drops", "s1", 2), limit] });
    }
    numbers.set({
      cotton: gram(inside),
      most: gram(most),
      full: `${digits((100 * inside) / most, 2)} %`,
      weight: `${gram(inside + cotton.dryMass())}, dry ${gram(cotton.dryMass())}`,
      coat: gram(coat.absorbedWater()),
      all: `${gram(inside + cotton.freeWater())} of ${poured} g`,
      time: `${digits(watch.value, 2)} ms`,
    });
    if (tipped) say("You lifted the raincoat, so its water runs over the edge into the tray. The cotton keeps the water that is inside it.");
    else if (poured >= MOST) say("Two cups are enough. Start again to pour more.");
    else if (waiting) say("Both get the same water. Watch the wet spot in the cotton grow.");
    else say("The raincoat is a bowl now. The cotton got darker and heavier, and where it is full, drops come out below.");
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      watch.run(step);
      const [cotton] = lanes;
      for (const { lab, skin, drops } of lanes) {
        skin.move(lab.positions(), lab === cotton.lab ? lab.fillings().map((f) => Math.min(f, 1)) : undefined);
        drops.move(lab.drops());
      }
      if (frames++ % 15 === 0) report();
      draw();
    },
  };
}
