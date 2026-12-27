// A strip of cloth hangs with its lower edge in water. The water climbs until its weight stops it.

import { View, colors } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, player, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { COTTON, ClothSkin } from "../cloth-skin.js";

const [COLUMNS, ROWS, SPACING] = [7, 31, 0.4 / 30];
const LENGTH = SPACING * (ROWS - 1);
/** The player shows a picture for every two seconds. */
const [PICTURES, SECONDS] = [60, 2];
const HOLDS = 4;
const MIDDLE = (COLUMNS - 1) / 2;
/** The upper row is row 0, so this gives the filling at a height above the water. */
const at = (fillings, row) => fillings[(ROWS - 1 - row) * COLUMNS + MIDDLE];

export function mount(root, { WetLab }) {
  const canvas = stage(root, "A strip of cloth in 3D that hangs with its lower edge in water. Drag to turn the view.", "tall");
  const run = player(root, { label: "Picture", interval: 0.06, onChange: () => draw() });
  const bar = controls(root);
  const spreads = bar.slider("Water spreads with", { min: 1, max: 20, value: 6, format: (v) => `${v} cm²/s` }, () => rebuild());
  const sinks = bar.slider("Water sinks with", { min: 0, max: 20, value: 6, format: (v) => `${v} mm/s` }, () => rebuild());
  const numbers = readouts(root, { time: "Time", water: "Water in the strip", half: "Half full up to", exact: "Half full in the end" });
  const say = caption(root);
  const chart = lineChart(root, { title: "How full the strip is", x: "Height above the water in centimeters", y: "Filling in percent" });
  const view = new View(canvas, { target: [0, 0.2, 0], fit: [0.2, 0.23], yaw: 0.5, pitch: 0.12 });
  const solids = new Solids(view);
  let skin = null;
  let positions = null;
  let pictures = [];

  function rebuild() {
    const lab = new WetLab(COLUMNS, ROWS, SPACING, 0.4, SPACING, LENGTH, true);
    lab.setFabric(HOLDS, spreads.value * 1e-4, sinks.value * 1e-3, 0);
    positions ??= lab.positions();
    skin ??= new ClothSkin(lab.triangles(), positions);
    pictures = [];
    // Fast spreading needs smaller steps, because a step moves only a part of the water.
    const steps = Math.ceil((SECONDS * spreads.value * 1e-4) / (0.05 * SPACING ** 2));
    for (let i = 0; i <= PICTURES; i++) {
      lab.fill((ROWS - 1) * COLUMNS, COLUMNS, 1);
      pictures.push({ fillings: lab.fillings(), water: lab.absorbedWater() });
      for (let k = 0; k < steps; k++) {
        lab.spread(SECONDS / steps);
        // The bath keeps the lower edge full.
        lab.fill((ROWS - 1) * COLUMNS, COLUMNS, 1);
      }
    }
    lab.free();
    run.setMax(PICTURES);
    draw();
  }

  /**
   * The height where the filling falls below one half, or the whole length. Between two rows the
   * filling falls by the same factor on each millimeter, as it does at rest.
   */
  function halfway(fillings) {
    for (let row = 1; row < ROWS; row++) {
      const [low, high] = [at(fillings, row - 1), at(fillings, row)];
      if (high < 0.5) return SPACING * (row - 1 + Math.log(low / 0.5) / Math.log(low / Math.max(high, 1e-9)));
    }
    return LENGTH;
  }

  function draw() {
    const { fillings, water } = pictures[run.step];
    skin.move(positions, fillings);
    view.clear();
    view.floor(0.2, 0.05, 0);
    solids.draw([{ mesh: skin, ...COTTON() }]);
    const half = 0.5 * SPACING * (COLUMNS - 1);
    view.capsule([-half - 0.03, LENGTH, 0], [half + 0.03, LENGTH, 0], 0.006, colors.shape);
    view.wireBox([-0.09, -0.02, -0.06], [0.09, 0.004, 0.06], colors.s1, 1.5, { lift: -50 });
    // Without sinking, the whole strip gets full in the end.
    const scale = sinks.value ? (0.1 * spreads.value) / sinks.value : Infinity;
    const end = Math.min(Math.LN2 * scale, LENGTH);
    view.line([-half - 0.02, end, 0], [half + 0.02, end, 0], colors.ink, 1.5, { dash: [6, 5], lift: 20 });
    view.flush();
    view.dirty = false;

    const heights = Array.from({ length: ROWS }, (_, row) => Number((100 * row * SPACING).toFixed(2)));
    const points = (filling) => heights.map((height, row) => [height, 100 * filling(row)]);
    chart.update({
      series: [
        { name: "Now", color: "s2", points: points((row) => at(fillings, row)) },
        { name: "In the end", color: "muted", quiet: true, points: points((row) => Math.exp((-row * SPACING) / scale)) },
      ],
    });
    numbers.set({
      time: `${run.step * SECONDS} s`,
      water: `${digits(1000 * water, 3)} g`,
      half: `${digits(100 * halfway(fillings), 3)} cm`,
      exact: end >= LENGTH ? "the upper end" : `${digits(100 * end, 3)} cm`,
    });
    say(run.step === 0
      ? "Only the edge in the water is wet. Press Play."
      : heights.every((height, row) => Math.abs(at(fillings, row) - Math.exp(-height / 100 / scale)) < 0.02)
        ? "The water is at rest. Now as much climbs in each second as sinks back."
        : "The dry fabric above pulls the water up. The higher it gets, the slower it goes.");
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
