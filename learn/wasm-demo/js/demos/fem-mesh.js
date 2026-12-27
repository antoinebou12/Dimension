// The same bar out of few and out of many triangles, next to the answer of beam theory.

import { View, colors, diverging, mix } from "../view.js";
import { caption, choice, controls, digits, legend, millimeters, readouts, stage } from "../ui.js";
import { barChart } from "../chart.js";

const ROWS = [1, 2, 4, 8, 16];
const LENGTH = 0.2;
const HALF = 0.02;
/** Rubber, as in the first demo. */
const [YOUNG, POISSON] = [1e6, 0.3];
/** The color scale ends here, in pascals. */
const STRONG = 1e5;
const PLACES = 40;

const name = (row) => `${10 * row * row} triangles`;
const percent = (part) => (Number.isFinite(part) ? `${Math.round(100 * part)}%` : "–");

export function mount(root, { FemBar }) {
  const pick = choice(root, "Mesh", ROWS.map((row) => [row, name(row)]), 1, () => show());
  const canvas = stage(root, "A bar bent by a force, with its triangles, and a dashed line where beam theory puts its axis");
  legend(root, [["high", "Pulled"], ["low", "Pushed"], ["s3", "Beam theory"]]);
  const bar = controls(root);
  const load = bar.slider("Force down", { min: 0.1, max: 4, step: 0.1, value: 0.5, format: (v) => `${v} N` }, () => compute());
  const numbers = readouts(root, { count: "Unknown numbers", tip: "The end moved down by", theory: "Beam theory says", part: "Part of the theory" });
  const say = caption(root);
  const chart = barChart(root, { title: "How far the end moves, as a part of what beam theory says", format: percent, onSelect: (i) => ((pick.value = ROWS[i]), show()) });
  const view = new View(canvas, { flat: true, target: [0.1, -0.042, 0], fit: [0.13, 0.09] });
  const models = ROWS.map((row) => new FemBar(row, YOUNG, POISSON));
  /** How far each end moved, or NaN until it is computed. */
  const tips = ROWS.map(() => NaN);
  let line = [];
  /** Meshes that still have to follow the slider, the one in the picture first. One per frame. */
  let waiting = [];

  function compute() {
    line = models[0].theory(-load.value, PLACES);
    waiting = ROWS.map((_, i) => i).sort((i, j) => (ROWS[j] === pick.value) - (ROWS[i] === pick.value));
    tips.fill(NaN);
  }

  function show() {
    const i = ROWS.indexOf(pick.value);
    const row = ROWS[i];
    const goal = -line.at(-1);
    chart.update(ROWS.map((r, k) => ({ name: name(r), value: tips[k] / goal, color: r === row ? "s1" : "muted", active: r === row })));
    numbers.set({
      count: 2 * 5 * row * (row + 1),
      tip: millimeters(tips[i]),
      theory: millimeters(goal),
      part: percent(tips[i] / goal),
    });
    say(load.value > 2
      ? "The bar bends so far now that beam theory is wrong. It adds up as if the force always had the whole length of the bar as its lever, but a bent bar reaches less far out. The finest mesh is the better answer here."
      : row === 1
        ? "Each triangle is as high as the bar. Look at the colors: a triangle has one stress for its whole area, so it cannot be pulled at its top and pushed at its bottom. This bar can hardly bend."
        : row < 8
          ? "More triangles on top of each other can take turns: pulled at the top, nothing in the middle, pushed at the bottom. The bar bends further, but it is still too stiff."
          : "Now the stress changes smoothly from top to bottom, and the end is almost where beam theory puts it.");
    view.dirty = true;
  }

  function draw() {
    const model = models[ROWS.indexOf(pick.value)];
    const [p, corners, stresses] = [model.points(), model.triangles(), model.stresses()];
    view.clear();
    view.polygon([[-0.02, -0.045, 0], [0, -0.045, 0], [0, 0.045, 0], [-0.02, 0.045, 0]], { fill: colors.shape, lift: -9 });
    view.polygon([[0, -HALF, 0], [LENGTH, -HALF, 0], [LENGTH, HALF, 0], [0, HALF, 0]], { stroke: colors.muted, width: 1, lift: -8 });
    for (let t = 0; t < corners.length / 3; t++) {
      const fill = diverging(stresses[2 * t] / STRONG);
      const points = [0, 1, 2].map((k) => [p[2 * corners[3 * t + k]], p[2 * corners[3 * t + k] + 1], 0]);
      view.polygon(points, { fill, stroke: mix(fill, colors.ink, 0.35), width: pick.value > 8 ? 0.3 : 0.7 });
    }
    view.path(Array.from(line, (y, i) => [(LENGTH * i) / PLACES, y, 0]), colors.s3, 3, { dash: [8, 7], lift: 3 });
    const tip = [...model.tip(), 0];
    view.dot([LENGTH, line.at(-1), 0], 6, colors.s3, { lift: 4 });
    view.dot(tip, 5, colors.ink, { lift: 5 });
    const length = 0.022 + 0.003 * load.value;
    view.arrow(tip, [0, -length, 0], colors.ink, 4, 5);
    view.text([tip[0], tip[1] - length, 0], `${load.value} N`, { dx: 0, dy: 17, align: "center" });
    view.flush();
  }

  compute();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (waiting.length) {
        const i = waiting.shift();
        models[i].settle(0, -load.value);
        tips[i] = -models[i].tip()[1];
        show();
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
