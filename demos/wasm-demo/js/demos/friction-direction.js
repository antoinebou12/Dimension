// Twelve blocks slide away from one place, on ground where friction depends on the direction. A plot
// shows the limit curve, and the force on one of the blocks.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";

const BLOCKS = 12;
/** Speed at the start in m/s, and steps per second. */
const SPEED = 3;
const RATE = 240;
/** Coefficients for forward, backward and sideways. */
const GROUNDS = {
  even: { limit: [0.3, 0.3, 0.3], note: "Even ground: the limit curve is a circle. Friction points straight back, so every block goes straight and all of them go equally far." },
  grain: { limit: [0.15, 0.15, 0.45], note: "Ground with a grain: forward and backward are the same, but sideways is harder. The curve is an ellipse, and the blocks turn towards the grain." },
  scales: { limit: [0.12, 0.5, 0.35], note: "Ground with a pile, like the skins under skis: easy forward, hard backward. The curve is no longer the same on both sides, and neither are the ways." },
  snake: { limit: [0.11, 0.14, 0.2], note: "Values that Hu and others measured for a snake on cloth: 0.11 forward, 0.14 backward and 0.20 sideways. The differences are small, but a snake can move with them." },
};
const DEGREE = Math.PI / 180;

export function mount(root, { frictionTrack, frictionLimitCurve, frictionSliding }) {
  const kind = choice(root, "Ground", [["even", "Even"], ["grain", "Grain"], ["scales", "One way"], ["snake", "Snake"]], "grain", (id) => {
    [forward.value, backward.value, sideways.value] = GROUNDS[id].limit;
    say(GROUNDS[id].note);
    change();
  });
  const grid = h("div", { class: "main-side" });
  root.append(grid);
  const [left, right] = [h("div", {}), h("div", {})];
  grid.append(left, right);
  const canvas = stage(left, "Twelve blocks that slide away from the middle of a floor, with their tracks, in 3D", "tall");
  const chart = stage(right, "Limit curve of friction, with the velocity of one block and the force on it");
  const numbers = readouts(right, { lean: "Friction and straight back differ by", turned: "The marked block turns from", way: "It slides" });
  legend(root, [["s2", "The marked block and its velocity"], ["s3", "Friction on it"], ["s1", "Limit curve"], ["muted", "Other blocks"]]);
  const say = caption(root);
  const bar = controls(root);
  const show = (v) => v.toFixed(2);
  const forward = bar.slider("Forward", { min: 0.05, max: 0.8, step: 0.01, value: 0.15, format: show }, () => own());
  const backward = bar.slider("Backward", { min: 0.05, max: 0.8, step: 0.01, value: 0.15, format: show }, () => own());
  const sideways = bar.slider("Sideways", { min: 0.05, max: 0.8, step: 0.01, value: 0.45, format: show }, () => own());
  const angle = bar.slider("Direction of the marked block", { min: -180, max: 180, step: 5, value: 50, format: (v) => `${v}°`.replace("-", "−") }, () => change());
  bar.button("Start again", () => (time = 0));

  const view = new View(canvas, { target: [0, 0, 0], fit: [2, 1.2], yaw: 0, pitch: 0.95 });
  const plot = new View(chart, { flat: true });
  let tracks = [];
  let curve = [];
  let size = 1;
  let longest = 0;
  let time = 0;
  let dirty = true;

  const limit = () => [forward.value, backward.value, sideways.value];

  function own() {
    const [a, b, c] = limit();
    say(a === b && b === c ? GROUNDS.even.note
      : a === b ? "Forward and backward are the same, so the curve is an ellipse. This is called anisotropic."
      : "Forward and backward differ, so the curve has two different halves. This is called asymmetric.");
    change();
  }

  function change() {
    tracks = Array.from({ length: BLOCKS }, (_, i) =>
      groups(frictionTrack(limit(), SPEED, angle.value * DEGREE + (2 * Math.PI * i) / BLOCKS, 0, 1 / RATE, 5000, false), 4));
    curve = groups(frictionLimitCurve(limit(), 180), 2);
    longest = Math.max(...tracks.map((t) => t.length)) / RATE;
    size = Math.max(...tracks.flatMap((t) => t.at(-1).slice(0, 2).map(Math.abs)));
    view.fit = [1.12 * size, 0.98 * size];
    view.resize();
    time = 0;
    const track = tracks[0];
    const last = track.at(-1);
    const end = track.at(-2);
    numbers.set({
      turned: `${angle.value}° to ${Math.round(Math.atan2(end[3], end[2]) / DEGREE)}°`.replaceAll("-", "−"),
      way: `${Math.hypot(last[0], last[1]).toFixed(2)} m far`,
    });
    dirty = true;
  }

  const now = (track) => Math.min(track.length - 1, Math.floor(time * RATE));
  // The plot shows y upward, so on the floor y points away from the reader.
  const floor = ([x, y], up = 0) => [x, up, -y];

  function drawFloor() {
    view.clear();
    const w = 1.15 * size;
    view.polygon([floor([-w, -w]), floor([-w, w]), floor([w, w]), floor([w, -w])], { fill: fade(colors.shape, 0.14), stroke: colors.line, lift: -90 });
    const even = forward.value === backward.value && forward.value === sideways.value;
    const oneWay = forward.value !== backward.value;
    const rows = 13;
    for (let i = 0; !even && i < rows; i++) {
      const y = w * ((2 * i + 1) / rows - 1);
      view.line(floor([-w, y]), floor([w, y]), colors.line, 1.2, { lift: -80 });
      // Chevrons point to the easy side.
      for (let k = 0; oneWay && k < rows; k++) {
        const x = w * ((2 * k + 1 + (i % 2)) / rows - 1);
        const s = ((forward.value < backward.value ? 0.4 : -0.4) * w) / rows;
        view.path([floor([x - s, y + Math.abs(s)]), floor([x, y]), floor([x - s, y - Math.abs(s)])], colors.line, 1.6, { lift: -80 });
      }
    }
    const half = 0.035 * size;
    for (let i = BLOCKS - 1; i >= 0; i--) {
      const track = tracks[i];
      const at = now(track);
      const color = i ? mix(colors.shape, colors.muted, 0.3) : colors.s2;
      const path = track.filter((_, k) => k <= at && (k % 12 === 0 || k === at)).map((p) => floor(p));
      view.path(path, i ? fade(colors.muted, 0.8) : colors.s2, i ? 1.5 : 3, { lift: -40 });
      const [x, y, vx, vy] = track[at];
      view.box(floor([x, y], half), [1.3 * half, half, half], [1, 0, 0, 0], color, { outline: i ? undefined : colors.ink });
      if (!i && (vx || vy)) {
        const long = (0.3 * size) / SPEED;
        view.arrow(floor([x, y], 2 * half), floor([vx * long, vy * long]), colors.s2, 3, 200);
      }
    }
    view.flush();
  }

  /** The largest coefficient has a round place on the axes. */
  const range = () => 1.35 * Math.max(...limit());

  function axes() {
    const most = range();
    const side = Math.min(plot.width - 66, plot.height - 66);
    const from = (plot.width - side + 30) / 2;
    return new Plot(plot, { x: [-most, most], y: [-most, most], box: [from, 26, from + side, 26 + side] });
  }

  /**
   * Direction of the velocity of the marked block, and its part of the speed at the start. When all
   * blocks rest, this is the start again, because a block at rest has no direction.
   */
  function motion() {
    const track = tracks[0];
    if (time >= longest) return [angle.value * DEGREE, 1];
    const [, , vx, vy] = track[Math.min(now(track), track.length - 2)];
    return [Math.atan2(vy, vx), Math.hypot(vx, vy) / SPEED];
  }

  draggable(plot, () => {
    const [direction] = motion();
    const long = 0.85 * range();
    return [axes().handle([long * Math.cos(direction), long * Math.sin(direction)], (x, y) => {
      const turned = Math.round(Math.atan2(y, x) / DEGREE / 5) * 5;
      if (turned === angle.value) return;
      angle.value = turned;
      change();
    }, 60)];
  });

  function drawCurve() {
    plot.clear();
    const a = axes();
    const most = range();
    a.axes({ x: "Friction along x, for a push of 1", y: "Friction along y" });
    const [direction, speed] = motion();
    const [ux, uy] = [Math.cos(direction), Math.sin(direction)];
    const [fx, fy] = frictionSliding(limit(), direction);
    numbers.set({ lean: `${(Math.acos(Math.min(1, -(fx * ux + fy * uy) / Math.hypot(fx, fy))) / DEGREE).toFixed(0)}°` });
    a.clip(() => {
      const c = plot.context;
      c.beginPath();
      curve.forEach(([x, y], i) => (i ? c.lineTo(a.px(x), a.py(y)) : c.moveTo(a.px(x), a.py(y))));
      c.fillStyle = fade(colors.s1, 0.12);
      c.fill();
      a.line(curve, colors.s1, 2.5);
      a.line([[-most, 0], [most, 0]], colors.line, 1);
      a.line([[0, -most], [0, most]], colors.line, 1);
      // Everything on this line takes away the same power. No force of the curve lies beyond it.
      a.line([[fx - 2 * most * uy, fy + 2 * most * ux], [fx + 2 * most * uy, fy - 2 * most * ux]], colors.muted, 1.5, [6, 5]);
    });
    const world = (x, y) => a.handle([x, y], () => {}).at;
    const arrow = (x, y, color, width) => {
      const [from, to] = [world(0, 0), world(x, y)];
      plot.arrow(from, [to[0] - from[0], to[1] - from[1], 0], color, width);
    };
    const long = most * (0.3 + 0.55 * speed);
    arrow(long * ux, long * uy, colors.s2, 3);
    arrow(fx, fy, colors.s3, 3.5);
    plot.flush();
  }

  say(GROUNDS[kind.value].note);
  change();
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) time = longest;
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (time < longest) {
        time += dt;
        dirty = true;
      }
      if (dirty || view.dirty || plot.dirty) {
        drawFloor();
        drawCurve();
      }
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
