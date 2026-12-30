// The first steps of Adam with and without the correction for averages that start at zero.

import { colors, draggable } from "../view.js";
import { Ground } from "../ground.js";
import { Relief } from "../relief.js";
import { USUAL, drawGoal, drawWay, percent, plain, walk } from "../adam-walk.js";
import { lineChart } from "../chart.js";
import { caption, controls, h, legend, player, readouts } from "../ui.js";

const STEPS = 30;
const NARROW = 10;
const SIZES = [0.8, 0.9, 0.95, 0.98, 0.99, 0.995, 0.999, 0.9999];
const KINDS = [["Corrected", "s3", true], ["Not corrected", "s2", false]];

export function mount(root, wasm) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Ground(left, "A long valley with the first steps of Adam, with and without the correction. The start can be dragged", { yaw: 0.25 });
  legend(left, KINDS.map(([name, color]) => [color, name]));
  const relief = new Relief(view, wasm.landscapePicture);
  const steps = player(left, { label: "Step", interval: 0.18, onChange: () => show() });
  const chart = lineChart(side, { title: "Length of each step along the valley", x: "Step", y: "Times the step size", height: 260 });
  const out = readouts(side, { first: "First step, not corrected", longest: "Longest step, not corrected" });
  const say = caption(root);
  const row = controls(root);
  const keepSlope = row.slider("Of the slope m stays", { min: 0, max: 0.95, step: 0.05, value: USUAL.keepSlope, format: percent }, () => change());
  const keepSquare = row.slider("Of the square v stays", { min: 0, max: SIZES.length - 1, value: SIZES.indexOf(USUAL.keepSquare), format: (v) => percent(SIZES[v]) }, () => change());
  const rate = row.slider("Step size α", { min: 0.02, max: 0.3, step: 0.01, value: 0.1, format: (v) => v.toFixed(2) }, () => change());

  let start = [-4.2, 1.2];
  let ways = [];

  function change() {
    const [m, v] = [keepSlope.value, SIZES[keepSquare.value]];
    ways = KINDS.map(([, , correct]) => walk(wasm, { narrow: NARROW, start, rate: rate.value, keepSlope: m, keepSquare: v, measure: true, correct, steps: STEPS }));
    const raw = lengths(ways[1]);
    const first = raw[0];
    out.set({ first: `${plain(first)} times`, longest: `${plain(Math.max(...raw))} times` });
    const parts = `After one step, m is only ${percent(1 - m)} of the slope, and √v is ${percent(Number(Math.sqrt(1 - v).toFixed(3)))} of its size.`;
    if (first > 1.05) say(`${parts} So their ratio is ${plain(first)} times too large. The steps are much too long until both averages are full.`);
    else if (first < 0.95) say(`${parts} So their ratio is only ${plain(first)} of what it should be. The first steps are too short.`);
    else say(`${parts} That is the same, so the first step is right. But √v fills up more slowly than m, so the next steps are too long.`);
    if (m === 0 && first > 1.05) say(`Without an average for the slope, only √v is wrong at first. It is ${percent(Number(Math.sqrt(1 - v).toFixed(3)))} of the size, so the first step is ${plain(first)} times too long.`);
    relief.show("valley", NARROW);
    steps.setMax(STEPS, STEPS);
  }

  const lengths = (stops) => stops.slice(0, STEPS).map(({ step }) => Math.abs(step[0]) / rate.value);

  function show() {
    view.dirty = true;
    chart.update({
      marker: Math.max(1, steps.step),
      series: KINDS.map(([name, color], k) => ({ name, color, points: lengths(ways[k]).map((v, i) => [i + 1, v]) })),
    });
  }

  function draw() {
    view.clear();
    relief.draw();
    drawGoal(view);
    [1, 0].forEach((k, i) => drawWay(view, ways[k], steps.step, colors[KINDS[k][1]], { lift: 1 + 5 * i, width: 3 }));
    view.dot([...start, 0], 7, colors.ink, { lift: 20 });
    view.flush();
  }

  draggable(view, () => [{
    at: [...start, 0],
    move: (to) => {
      start = relief.inside(to);
      change();
    },
  }]);
  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
