// Half of a can from above. A finger presses into its wall and shows where the metal starts to flow.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";
import { clamp } from "../math.js";

const [RADIUS, FINGER, PIECES] = [0.033, 0.006, 40];
/** Aluminium: Young's modulus, Poisson's ratio, density, yield stress and hardening. */
const [YOUNG, POISSON, DENSITY, LIMIT, HARDENING] = [70e9, 0.33, 2720, 280e6, 400e6];
const BUDGET = 8;
/** The finger is this fast in the simulated world, in m/s. */
const SPEED = 3;
/** This much flow is drawn in the full color. */
const MUCH = 0.006;
const START = [0, RADIUS + FINGER + 0.004];
/** What the finger does before somebody drags it. */
const SHOW = [[0, 0.024], START];

export function mount(root, { FingerLab }) {
  const canvas = stage(root, "Half of a can from above, with a finger that presses into the wall. Drag the finger");
  const view = new View(canvas, { flat: true, target: [0, 0.021, 0], fit: [0.045, 0.027] });
  const bar = controls(root);
  const wall = bar.slider("Wall", { min: 0.1, max: 0.6, step: 0.1, value: 0.3, format: (v) => `${v} mm` }, () => restart());
  const flows = bar.toggle("The metal can flow", true, () => restart());
  iconButton(bar, "again", "New wall", () => restart());
  const numbers = readouts(root, { depth: "Pressed in", force: "Force", sharpest: "Sharpest bend", limit: "Stays bent below", left: "Dent without the finger" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Force of the finger", x: "How far the finger is in, in mm", y: "Force", height: 200, format: (v) => `${digits(v, 2)} N` });
  let lab, state;

  function restart() {
    lab?.free();
    lab = new FingerLab(PIECES, ...START, FINGER, new Float64Array([YOUNG, POISSON, DENSITY, wall.value / 1000, flows.checked ? LIMIT : Infinity, HARDENING]));
    state = { goal: null, show: 0, curve: [], force: 0, deepest: 0, left: null };
    view.dirty = true;
  }

  /** How far the finger is inside of the can as it was at first. */
  const depth = () => RADIUS + FINGER - Math.hypot(...lab.place());

  draggable(view, () => {
    const [x, y] = lab.place();
    return [{ at: [x, y, 0], reach: 60, move: ([a, b]) => (state.goal = [clamp(a, -0.024, 0.024), clamp(b, 0.012, START[1])]) }];
  });

  function advance() {
    const goal = state.goal ?? SHOW[Math.min(state.show, SHOW.length - 1)];
    const start = performance.now();
    while (performance.now() - start < BUDGET) {
      lab.follow(...goal, SPEED, 100);
      const now = Math.hypot(...lab.force());
      state.force += 0.2 * (now - state.force);
      const deep = 1000 * depth();
      state.deepest = Math.max(state.deepest, deep);
      const last = state.curve.at(-1);
      if (deep > 0 && (!last || Math.abs(deep - last[0]) > 0.25)) state.curve.push([deep, state.force]);
      const [x, y] = lab.place();
      if (Math.hypot(x - goal[0], y - goal[1]) < 1e-6) {
        if (!state.goal) state.show++;
        break;
      }
    }
    if (state.curve.length > 500) state.curve.splice(0, 100);
  }

  function draw(line, flowed, bends) {
    view.clear();
    const at = (points, i) => [points[2 * i], points[2 * i + 1], 0];
    const start = lab.startLine();
    const wide = Math.max(3.5, (wall.value / 1000) * view.scale);
    for (let i = 0; i + 1 < flowed.length; i++) {
      view.line(at(start, i), at(start, i + 1), colors.muted, 1.2, { dash: [4, 5], lift: -10 });
      const share = clamp(Math.max(flowed[i], flowed[i + 1]) / MUCH, 0, 1);
      view.line(at(line, i), at(line, i + 1), mix(mix(colors.shape, colors.ink, 0.25), colors.s2, Math.sqrt(share)), wide);
    }
    for (const x of [-RADIUS, RADIUS]) {
      view.polygon([[x - 0.004, -0.0045, 0], [x + 0.004, -0.0045, 0], [x + 0.004, 0.0025, 0], [x - 0.004, 0.0025, 0]], { fill: mix(colors.muted, colors.stage, 0.55), lift: 5 });
    }
    view.text([RADIUS, 0, 0], "held", { dx: 0, dy: 22, align: "center", color: colors["ink-2"] });
    const [x, y] = lab.place();
    view.push(20, (c) => {
      const [px, py] = view.project([x, y, 0]);
      c.beginPath();
      c.arc(px, py, FINGER * view.scale - wide / 2, 0, 7);
      c.fillStyle = fade(colors.s1, 0.85);
      c.fill();
    });
    const [fx, fy] = lab.force();
    if (state.force > 0.02) {
      const size = 0.016 * Math.min(1, state.force / (65 * wall.value ** 2));
      const total = Math.hypot(fx, fy) || 1;
      view.arrow([x, y, 0], [(size * fx) / total, (size * fy) / total, 0], colors.ink, 2.5, 30);
    }
    // The place with the sharpest bend.
    let worst = 0;
    bends.forEach((b, i) => Math.abs(b) > Math.abs(bends[worst]) && (worst = i));
    const sharp = Math.abs(bends[worst]);
    if (sharp > 8) {
      const place = at(line, worst);
      view.dot(place, 4.5, sharp * lab.tightest > 1 && flows.checked ? colors.s2 : colors.s3, { lift: 40 });
      view.text(place, `radius ${digits(1000 / sharp, 2)} mm`, { dx: place[0] > 0.01 ? -10 : 12, dy: 22, align: place[0] > 0.01 ? "right" : "left" });
    }
    view.flush();
    return sharp;
  }

  function frame() {
    advance();
    const [line, flowed, bends] = [lab.line(), lab.flowed(), lab.bends()];
    const sharp = draw(line, flowed, bends);
    const deep = 1000 * depth();
    const free = deep < 0 && state.force < 0.02;
    let left = 0;
    for (let i = 0; i < flowed.length; i++) left = Math.max(left, RADIUS - Math.hypot(line[2 * i], line[2 * i + 1]));
    numbers.set({
      depth: `${Math.max(0, deep).toFixed(1)} mm`,
      force: `${digits(state.force < 0.02 ? 0 : state.force, 2)} N`,
      sharpest: sharp < 1 ? "none" : `${digits(1000 / sharp, 2)} mm`,
      limit: flows.checked ? `${digits(1000 * lab.tightest, 2)} mm` : "never",
      left: free ? `${(1000 * left).toFixed(1)} mm` : "–",
    });
    if (state.curve.length > 1) chart.update({ series: [{ name: "Force", color: "s1", points: state.curve }] });
    const bent = flowed.some((x) => x > 1e-5);
    say(free && state.deepest > 0
      ? bent
        ? "The finger is gone, and the dent stays: the orange metal has a new shape at rest. Drag the finger to press again."
        : "The finger is gone, and the wall is round again. Drag the finger to press further."
      : bent
        ? "The bend is sharper than the limit, so the metal flows there. Only the rest of the bend will spring back."
        : "The wall gives way, but all of the bend is still elastic. Drag the finger to press yourself.");
  }

  restart();
  return { frame, redraw: () => draw(lab.line(), lab.flowed(), lab.bends()) };
}
