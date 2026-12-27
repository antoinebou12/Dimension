// One step of a chain with a weight: the solver corrects one joint after the other, and the forces
// find their way to the right ones.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { Plot, label } from "../plot.js";

const RODS = 7;
const JOINTS = RODS + 1;
const ROUNDS = 60;
const LONG = 5000;
/** Steps of ten rounds that come before, for the start with the last pushes. */
const EARLIER = 10;
const RATIOS = [1, 2, 5, 10, 20, 50, 100];

export function mount(root, { ConstraintRounds }) {
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A chain of rods with a weight. A bar next to each joint shows its force now, and a line shows the right force.", "tall");
  legend(left, [["s1", "Force of the joint now"], ["ink", "Right force"], ["s2", "Joint that was just corrected"]]);
  const steps = player(left, { label: "Step", interval: 0.45, onChange: () => (view.dirty = true) });
  const say = caption(left);
  const bar = controls(right);
  const ratio = bar.slider("Mass of the weight", { min: 0, max: RATIOS.length - 1, value: 3, format: (v) => `${RATIOS[v]} rods` }, () => measure());
  const warm = bar.toggle("Start with the pushes of the last step", false, () => measure());
  const numbers = readouts(right, { top: "Force at the top", right: "Right force there", rounds: "Rounds until 1 % is missing" });
  right.append(h("h3", {}, "What is missing at the top"));
  const chart = new View(stage(right, "Error of the force at the top against the number of rounds, with and without the pushes of the last step", "low"), { flat: true });
  right.append(h("h3", {}, "The equations as a matrix"));
  const grid = new View(stage(right, "The matrix of the system. Only the diagonal and the entries beside it are not zero.", "low"), { flat: true });
  const view = new View(canvas, { flat: true, target: [0.55, 1.36, 0], fit: [1.15, 1.5] });

  let runs = {};
  let history = [];
  let right0 = [];
  let matrix = [];

  /** Forces after each step of the player: joint by joint in the first round, then round by round. */
  function record() {
    const run = new ConstraintRounds(RODS, RATIOS[ratio.value], warm.checked ? EARLIER : 0);
    right0 = [...run.right()];
    matrix = run.matrix();
    history = [{ forces: [...run.forces()], round: 0 }];
    for (let j = 0; j < JOINTS; j++) {
      run.correctJoint(j);
      history.push({ forces: [...run.forces()], round: 1, joint: j });
    }
    for (let k = 2; k <= ROUNDS; k++) {
      run.round();
      history.push({ forces: [...run.forces()], round: k });
    }
    run.free();
  }

  /** What is missing at the top after 0 to 1000 rounds. */
  function errors(earlier) {
    const run = new ConstraintRounds(RODS, RATIOS[ratio.value], earlier);
    const goal = run.right()[0];
    const out = [];
    for (let k = 0; k <= LONG; k++) {
      if (k) run.round();
      out.push(Math.abs(run.forces()[0] / goal - 1));
    }
    run.free();
    return out;
  }

  function measure() {
    runs = { cold: errors(0), warm: errors(EARLIER) };
    record();
    const now = warm.checked ? runs.warm : runs.cold;
    const enough = now.findIndex((e) => e < 0.01);
    numbers.set({ right: `${digits(right0[0])} N`, rounds: enough < 0 ? `more than ${LONG}` : enough });
    steps.setMax(history.length - 1);
    view.dirty = chart.dirty = grid.dirty = true;
  }

  function draw() {
    const { forces, joint, round } = history[steps.step];
    const top = 2.7;
    const long = 2 / RODS;
    const most = Math.max(...right0);
    const width = (f) => (1.35 * f) / most;
    view.clear();
    view.line([-0.45, top, 0], [0.1, top, 0], colors.muted, 5);
    const edge = mix(colors.shape, colors.ink, 0.35);
    for (let i = 0; i < RODS; i++) {
      const [y0, y1] = [top - i * long, top - (i + 1) * long];
      view.polygon([[-0.2, y0, 0], [-0.13, y0, 0], [-0.13, y1, 0], [-0.2, y1, 0]], { fill: colors.shape, stroke: edge });
    }
    const half = 0.07 * Math.min(3.5, Math.cbrt(RATIOS[ratio.value]));
    const [x, y] = [-0.165, 0.7 - half];
    view.polygon([[x - half, y - half, 0], [x + half, y - half, 0], [x + half, y + half, 0], [x - half, y + half, 0]], { fill: colors.shape, stroke: edge, width: 1.5 });
    for (let j = 0; j < JOINTS; j++) {
      const at = top - j * long;
      const now = joint === j;
      const color = now ? colors.s2 : colors.s1;
      const size = Math.max(0, width(forces[j]));
      view.polygon([[0, at - 0.05, 0], [size, at - 0.05, 0], [size, at + 0.05, 0], [0, at + 0.05, 0]], { fill: color });
      const goal = width(right0[j]);
      view.line([goal, at - 0.09, 0], [goal, at + 0.09, 0], colors.ink, 2.5, { lift: 5 });
      view.dot([-0.165, at, 0], now ? 7 : 5, now ? colors.s2 : colors.ink, { lift: 10 });
    }
    view.flush();
    numbers.set({ top: `${digits(forces[0])} N` });
    if (steps.step === 0) {
      say(warm.checked
        ? "The chain has hung there for ten steps, and each step had ten rounds. This step starts with the pushes of the last one."
        : "All joints start without a force, so everything falls. The solver now goes from the top to the bottom, one joint after the other.");
    } else if (joint != null) {
      say(joint === 0
        ? "The first joint stops the first rod. It knows nothing of the rods below, so it only carries one of them."
        : joint === JOINTS - 1
          ? "The last joint feels the weight. But this pulls the lowest rod down again, and the joint above it is wrong now."
          : `Joint ${joint + 1} stops the next rod. Its push also pulls at the rod above, so the joint before is not right any more.`);
    } else {
      say(`After ${round} rounds. In each round, the news about the weight gets one joint further up.`);
    }
  }

  function drawChart() {
    chart.clear();
    const plot = new Plot(chart, { x: [1, LONG], y: [0, 100], box: [44, 14, -12, -38], log: true });
    plot.axes({ x: "Rounds", xs: [1, 10, 100, 1000], ys: [0, 50, 100], formatY: (v) => `${v} %` });
    const { round } = history[steps.step];
    if (round) plot.stroke([[plot.px(round), plot.top], [plot.px(round), plot.bottom]], colors.muted, 1.5, [4, 4]);
    for (const [name, color, text] of [["cold", "s1", "from zero"], ["warm", "s3", "from the last step"]]) {
      const points = runs[name].map((e, k) => [k, Math.min(100, 100 * e)]).slice(1);
      plot.line(points, colors[color], (name === "warm") === warm.checked ? 3.5 : 1.8);
      const spot = name === "cold" ? (points.find(([, e]) => e < 62) ?? points.at(-1)) : points[0];
      label(chart.context, plot.px(spot[0]) + 8, plot.py(spot[1]) - 7, text, { color: colors[color] });
    }
  }

  function drawMatrix() {
    grid.clear();
    const { context: c, width, height } = grid;
    const size = Math.min(height - 16, width * 0.55);
    const cell = size / JOINTS;
    const [x0, y0] = [12, (height - size) / 2];
    const at = (i, j) => matrix[(2 * i + 1) * 2 * JOINTS + 2 * j + 1];
    const { joint } = history[steps.step];
    for (let i = 0; i < JOINTS; i++) {
      for (let j = 0; j < JOINTS; j++) {
        const value = at(i, j);
        c.fillStyle = Math.abs(value) < 1e-9 ? fade(colors.muted, 0.12) : value > 0 ? fade(colors.high, 0.25 + 0.35 * value) : fade(colors.low, 0.25 + 0.5 * -value);
        c.fillRect(x0 + j * cell + 1, y0 + i * cell + 1, cell - 2, cell - 2);
      }
      if (i === joint) {
        c.strokeStyle = colors.s2;
        c.lineWidth = 2.5;
        c.strokeRect(x0, y0 + i * cell, size, cell);
      }
    }
    const text = [
      ["Row: one joint", colors.ink],
      [`${digits(at(1, 1))}  itself`, colors.high],
      [`${digits(at(1, 2)).replace("-", "−")}  a neighbor`, colors.low],
      ["0  all others", colors.muted],
      [`Last corner: ${digits(at(JOINTS - 1, JOINTS - 1))}`, colors.ink],
    ];
    text.forEach(([line, color], i) => label(c, x0 + size + 14, y0 + 16 + 21 * i, line, { color, light: i > 0 }));
  }

  measure();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty || chart.dirty || grid.dirty) {
        draw();
        drawChart();
        drawMatrix();
      }
      view.dirty = chart.dirty = grid.dirty = false;
    },
  };
}
