// The four numbers of one link, one move after the other.

import { beside, tube } from "../arm-parts.js";
import { direction, drawFrame, drawTurn, up } from "../robot.js";
import { controls, digits, legend, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";
import { mulAdd } from "../math.js";

const DEG = 180 / Math.PI;
const MOVES = ["θ", "d", "a", "α"];

export function mount(root, { linkFrame }) {
  const view = new View(stage(root, "Two frames, and the four moves that lead from one to the other"), { target: [0.42, 0.42, 0], fit: [1.15, 0.85], yaw: 0.45, pitch: 0.35 });
  legend(root, [["low", "x axis"], ["s3", "y axis"], ["s1", "z axis"], ["s2", "The move that happens now"]]);
  const bar = controls(root);
  const angle = (v) => `${Math.round(v)}°`;
  const meters = (v) => `${v.toFixed(2)} m`;
  const change = () => {
    playing = false;
    dirty = true;
  };
  const theta = bar.slider("θ, turn around z", { min: -180, max: 180, value: 50, format: angle }, change);
  const d = bar.slider("d, go along z", { min: 0, max: 0.9, step: 0.01, value: 0.55, format: meters }, change);
  const a = bar.slider("a, go along x", { min: 0, max: 1, step: 0.01, value: 0.8, format: meters }, change);
  const alpha = bar.slider("α, turn around x", { min: -180, max: 180, value: 60, format: angle }, change);
  const moves = bar.slider("Moves done", { min: 0, max: 4, step: 0.01, value: 0, format: (v) => (v >= 4 ? "all four" : `${MOVES[Math.floor(v)]} is next`) }, change);
  bar.button("Show the moves", () => {
    moves.value = 0;
    playing = true;
  });

  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!playing) moves.value = 4;
  let dirty = true;

  const at = (count) => [...linkFrame(theta.value / DEG, d.value, a.value, alpha.value / DEG, count)];

  function draw() {
    const done = moves.value;
    const now = at(done);
    const [start, turned, raised, shifted] = [0, 1, 2, 3].map(at);
    view.clear();
    view.floor(1, 0.25);
    const rod = mix(colors.shape, colors.ink, 0.12);
    // The link goes up along the axis of the joint, and then out along the common normal.
    const here = now.slice(0, 3);
    const corner = [0, 0, Math.min(here[2], d.value)];
    tube(view, [0, 0, 0], up([0, 0, 1]), 0.055, 0.16, rod);
    if (done > 1) view.capsule(up([0, 0, 0]), up(corner), 0.022, rod);
    if (done > 2) view.capsule(up(corner), up(here), 0.022, rod);
    if (done > 3) tube(view, up(here), up(direction(now, [0, 0, 1])), 0.055, 0.16, rod);
    drawFrame(view, start, 0.3, { alpha: 0.5, width: 2.5 });
    drawFrame(view, now, 0.36, { names: true, width: 4 });

    const part = (k) => Math.max(0, Math.min(1, done - k));
    const tone = (k) => (done >= k && done < k + 1 ? colors.s2 : fade(colors.s2, 0.55));
    if (part(0)) {
      drawTurn(view, [0, 0, 0], [0, 0, 1], 0.24, [1, 0, 0], (part(0) * theta.value) / DEG, tone(0));
      name(mulAdd([0, 0, 0], middle(theta.value / DEG, [1, 0, 0], [0, 1, 0]), 0.3), `θ ${angle(theta.value)}`);
    }
    if (part(1) && d.value > 0.02) {
      const [side] = beside([0, 0, 1]);
      const from = mulAdd([0, 0, 0], side, 0.09);
      view.arrow(up(from), up([0, 0, part(1) * d.value]), tone(1), 3, 20);
      name(mulAdd(from, [0, 0, 1], 0.55 * d.value), `d ${digits(d.value, 2)} m`, "right", -8);
    }
    if (part(2) && a.value > 0.02) {
      const x = direction(raised, [1, 0, 0]);
      const from = mulAdd(raised, [0, 0, 1], 0.08);
      view.arrow(up(from), up(x.map((v) => v * part(2) * a.value)), tone(2), 3, 20);
      name(mulAdd(from, x, 0.5 * a.value), `a ${digits(a.value, 2)} m`, "center", 0);
    }
    if (part(3)) {
      const x = direction(turned, [1, 0, 0]);
      const [y, z] = [[0, 1, 0], [0, 0, 1]].map((v) => direction(shifted, v));
      drawTurn(view, shifted.slice(0, 3), x, 0.24, z, (part(3) * alpha.value) / DEG, tone(3));
      // Turning z around x leads to −y first.
      name(mulAdd(shifted, middle(alpha.value / DEG, z, y.map((v) => -v)), 0.3), `α ${angle(alpha.value)}`);
    }
    view.flush();
  }

  const middle = (turn, u, v) => u.map((x, i) => x * Math.cos(turn / 2) + v[i] * Math.sin(turn / 2));
  const name = (p, text, align = "center", dx = 0) => view.text(up(p.slice(0, 3)), text, { align, dx, dy: align === "center" ? -6 : 4, color: colors.s2 });

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (playing) {
        moves.value += 1.1 * dt;
        playing = moves.value < 4;
        dirty = true;
      }
      if (!dirty && !view.dirty) return;
      draw();
      dirty = false;
      view.dirty = false;
    },
  };
}
