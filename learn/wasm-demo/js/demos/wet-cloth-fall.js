// Three equal towels fall: a dry one, a half full one and a full one. The air slows the light one more.

import { View, colors, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { controls, digits, h, player, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin } from "../cloth-skin.js";

const [SIZE, SPACING, DENSITY, HEIGHT] = [13, 0.03, 0.4, 1.4];
const [STEP, PARTS, GRAVITY] = [1 / 60, 2, 9.81];
const LANES = [
  { name: "Dry", filling: 0, color: "s1", x: -0.5 },
  { name: "Half full", filling: 0.5, color: "s2", x: 0 },
  { name: "Full", filling: 1, color: "s3", x: 0.5 },
];

export function mount(root, { WetLab }) {
  const canvas = stage(root, "Three towels in 3D that fall next to each other. Drag to turn the view.", "tall");
  const run = player(root, { label: "Picture", interval: 0.05, onChange: () => draw() });
  const bar = controls(root);
  const holds = bar.slider("The fabric holds", { min: 0, max: 8, step: 0.5, value: 4, format: (v) => `${v} times its weight` }, () => rebuild());
  const air = bar.slider("Resistance of the air", { min: 0, max: 5, step: 0.25, value: 2, format: (v) => `${v} kg/(m²·s)` }, () => rebuild());
  const grid = h("div", { class: "columns" });
  root.append(grid);
  for (const lane of LANES) {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${lane.color})` }), lane.name));
    grid.append(cell);
    lane.numbers = readouts(cell, { mass: "Weight", speed: "Speed now", top: "Largest possible speed", lands: "On the floor after" });
  }
  const chart = lineChart(root, { title: "Speed of the fall", x: "Seconds", y: "Meters per second" });
  const view = new View(canvas, { target: [0, 0.72, 0], fit: [0.8, 0.82], yaw: 0.35, pitch: 0.12 });
  const solids = new Solids(view);
  let lanes = [];

  function rebuild() {
    lanes.forEach((lane) => solids.free(lane.skin));
    const middle = (SIZE * SIZE - 1) / 2;
    lanes = LANES.map((lane) => {
      const lab = new WetLab(SIZE, SIZE, SPACING, DENSITY, 0.02, HEIGHT, false);
      lab.setFabric(holds.value, 0, 0, 0);
      lab.setRoom(air.value, 5, 10);
      if (holds.value > 0) lab.fill(0, SIZE * SIZE, lane.filling);
      const pictures = [{ positions: lab.positions(), speed: 0 }];
      let lands = null;
      while (lands == null) {
        for (let k = 0; k < PARTS; k++) lab.step(STEP / PARTS);
        const positions = lab.positions();
        const speed = lab.falling(middle);
        if (positions[3 * middle + 1] < 0.02 || pictures.length > 600) lands = pictures.length;
        else pictures.push({ positions, speed });
      }
      const mass = lab.dryMass() + lab.absorbedWater();
      const area = (SPACING * (SIZE - 1)) ** 2;
      const skin = new ClothSkin(lab.triangles(), pictures[0].positions);
      // It lies on the floor from now on.
      pictures.push({ positions: lab.positions(), speed: 0 });
      lab.free();
      return { ...lane, pictures, lands, mass, skin, top: air.value ? (mass * GRAVITY) / (air.value * area) : Infinity };
    });
    run.setMax(Math.max(...lanes.map((lane) => lane.lands)) + 6);
    draw();
  }

  function draw() {
    view.clear();
    view.floor(0.9, 0.15);
    const now = (lane) => lane.pictures[Math.min(run.step, lane.pictures.length - 1)];
    const items = lanes.map((lane) => {
      lane.skin.move(now(lane).positions);
      return { mesh: lane.skin, place: [lane.x, 0, 0], color: colors[lane.color], core: mix(colors[lane.color], colors.stage, 0.4) };
    });
    solids.draw(items, { shadows: true });
    view.flush();
    view.dirty = false;
    for (const lane of lanes) {
      lane.numbers.set({
        mass: `${digits(1000 * lane.mass, 3)} g`,
        speed: run.step >= lane.lands ? "on the floor" : `${digits(now(lane).speed, 2)} m/s`,
        top: Number.isFinite(lane.top) ? `${digits(lane.top, 2)} m/s` : "no limit",
        lands: `${digits(lane.lands * STEP, 2)} s`,
      });
    }
    chart.update({
      series: lanes.map(({ name, color, pictures }) => ({ name, color, points: pictures.slice(0, -1).map((p, i) => [Number((i * STEP).toFixed(3)), p.speed]) })),
      marker: Number((run.step * STEP).toFixed(3)),
    });
  }

  rebuild();
  return {
    redraw: () => draw(),
    frame(dt) {
      run.tick(dt);
      if (view.dirty) draw();
    },
  };
}
