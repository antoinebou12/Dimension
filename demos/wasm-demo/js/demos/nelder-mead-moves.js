// One step of Nelder and Mead: the height of the mirrored corner decides which place comes next.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, h, stage } from "../ui.js";

const [LOWEST, SECOND, HIGHEST] = [2, 5, 8];
const TOP = 10;
/** The triangle: lowest corner, second one, and the highest one that moves. */
const A = [-0.55, 0.75];
const B = [0.05, -0.8];
const C = [-1.75, -0.35];
const MIDDLE = [0, 1].map((k) => (A[k] + B[k]) / 2);
/** A place on the line: 1 is the highest corner, 0 the middle of the others, −1 the mirrored corner. */
const on = (t) => MIDDLE.map((m, k) => m + t * (C[k] - m));
/** For each plan of the binding: its name, the place that comes next, and the heights that it is for. */
const PLANS = [
  { name: "Twice as far", at: -2, from: 0, to: LOWEST, text: "The mirrored corner is lower than all others. The direction is good, so the search also tries to go twice as far, and takes the lower one of both places." },
  { name: "Stay there", at: -1, from: LOWEST, to: SECOND, text: "The mirrored corner is lower than one of the corners that stay. That is good enough. It is not the highest corner any more, so the next step moves another one." },
  { name: "Half of the way", at: -0.5, from: SECOND, to: HIGHEST, text: "The mirrored corner would be the highest again. The search tries half of the way. If that is no better, all corners shrink to the lowest one." },
  { name: "Inside", at: 0.5, from: HIGHEST, to: TOP, text: "The mirrored corner is no better than before, so the lowest point is probably not on that side. The search tries a place inside. If that is no better than the highest corner, all corners shrink to the lowest one." },
];
const flat = ([x, y]) => [x, y, 0];

export function mount(root, { trianglePlan }) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new View(stage(left, "A triangle, its mirrored highest corner, and the places on the line through both"), { flat: true, target: [0.5, 0, 0], fit: [2.6, 1.3] });
  const scale = new View(stage(side, "The heights of the three corners, and the height of the mirrored corner to drag"), { flat: true });
  const say = caption(root);
  const height = controls(root).slider("Height at the mirrored corner", { min: 0, max: TOP, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => change());
  let plan = 0;
  /** The present place of the corner that moves, on its way to the place of the plan. */
  let shown = PLANS[0].at;

  function change() {
    plan = trianglePlan(height.value, LOWEST, SECOND, HIGHEST);
    say(PLANS[plan].text);
    view.dirty = true;
  }

  function corner(place, name, color, look) {
    view.dot(flat(place), 8, color, { lift: 5 });
    view.text(flat(place), name, { color, ...look });
  }

  function draw() {
    view.clear();
    view.line(flat(on(1)), flat(on(-2.15)), colors.muted, 1.5, { dash: [4, 6] });
    view.polygon([A, B, C].map(flat), { fill: fade(colors.s1, 0.2), stroke: colors.s1, width: 2.5, lift: 1 });
    view.polygon([A, B, on(shown)].map(flat), { fill: fade(colors.s3, 0.2), stroke: colors.s3, width: 3, lift: 2 });
    view.dot(flat(MIDDLE), 4, colors.muted, { lift: 3 });
    PLANS.forEach(({ at, name }, i) => {
      const active = i === plan;
      const color = active ? colors.s3 : colors.muted;
      view.dot(flat(on(at)), active ? 9 : 6, color, { lift: active ? 6 : 4 });
      if (active || at === -1) view.text(flat(on(at)), active ? name : "Mirrored", { dx: i ? 0 : 12, dy: at === -1 ? 28 : -18, align: i ? "center" : "right", color });
    });
    corner(A, "Lowest", colors.s1, { dx: -12, dy: -8, align: "right" });
    corner(B, "Second", colors.s1, { dx: -12, dy: 16, align: "right" });
    corner(C, "Highest", colors.s2, { dx: -4, dy: 26, align: "center" });
    view.flush();
    drawScale();
  }

  const plotOf = () => new Plot(scale, { x: [0, 1], y: [0, TOP], box: [16, 26, -12, -14] });

  function drawScale() {
    scale.clear();
    const plot = plotOf();
    PLANS.forEach(({ name, from, to }, i) => {
      const active = i === plan;
      plot.bar(0, 1, from, to, active ? fade(colors.s3, 0.22) : fade(colors.muted, i % 2 ? 0.05 : 0.1));
      plot.label(plot.right - 8, (plot.py(from) + plot.py(to)) / 2 + 5, name, { align: "right", color: active ? colors.s3 : colors.muted, light: !active, size: 14 });
    });
    for (const [v, name, color] of [[LOWEST, "Lowest", colors.s1], [SECOND, "Second", colors.s1], [HIGHEST, "Highest", colors.s2]]) {
      plot.stroke([[plot.left, plot.py(v)], [plot.right, plot.py(v)]], color, 2);
      plot.label(plot.left + 6, plot.py(v) - 6, name, { color });
    }
    plot.label(plot.left, plot.top - 10, "Height", { color: colors.muted, light: true });
    const x = plot.px(0.42);
    plot.stroke([[x, plot.bottom], [x, plot.py(height.value)]], fade(colors.s3, 0.6), 3);
    plot.dot([0.42, height.value], 9, colors.s3);
  }

  draggable(scale, () => [plotOf().handle([0.42, height.value], (_, v) => {
    height.value = Math.max(0, Math.min(TOP, v));
    change();
  }, 1e9)]);
  change();
  return {
    redraw: draw,
    frame(dt) {
      const goal = PLANS[plan].at;
      if (shown !== goal) {
        const step = 5 * dt * Math.max(0.3, Math.abs(goal - shown));
        shown = Math.abs(goal - shown) <= step ? goal : shown + Math.sign(goal - shown) * step;
        view.dirty = true;
      }
      if (view.dirty || scale.dirty) draw();
      view.dirty = scale.dirty = false;
    },
  };
}
