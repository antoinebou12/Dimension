// A flat cut through a decal: why the picture gets smeared on a steep side, and what the fade does.

import { View, colors, draggable, fade, mix } from "../view.js";
import { letters, stroke } from "../flat.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const BANDS = 8;
const STEPS = 1200;
const SIDE = 1.15;
/** The slide and the two strips below the ground, in the units of the picture. */
const SLIDE = 0.16;
const STRIP = -2.02;

/** A floor, a side that goes down by an angle, and a lower floor. Beyond 90°, it hangs over. */
function ground(steep) {
  const angle = (steep * Math.PI) / 180;
  const [x, y] = [0.35 + SIDE * Math.cos(angle), -SIDE * Math.sin(angle)];
  return [[-3.4, 0], [0.35, 0], [x, y], [x + 3.4, y]];
}

export function mount(root, { decalSection }) {
  const canvas = stage(root, "A decal above a floor with a step, seen from the side", "tall");
  const view = new View(canvas, { flat: true, target: [0, -0.5, 0], fit: [3.05, 2.2] });
  legend(root, [["s1", "Even stripes of the picture"], ["s2", "The box and its light"]]);
  const say = caption(root);
  const bar = controls(root);
  const steep = bar.slider("Steepness of the side", { min: 0, max: 110, step: 1, value: 72, format: (v) => `${v}°` }, compute);
  const depth = bar.slider("Depth of the box", { min: 0.2, max: 3, step: 0.05, value: 2.6, format: (v) => v.toFixed(2) }, compute);
  const gone = bar.slider("Gone at an angle of", { min: 30, max: 89, step: 1, value: 75, format: (v) => `${v}°` }, compute);
  const fades = bar.toggle("Fade with the angle", false, compute);
  const out = readouts(root, { angle: "Angle to the decal", stretch: "Longest stripe", left: "Left on the side" });

  let at = 0.5;
  let shape = [];
  let points = [];
  let center = [0, 0];
  let up = [0, 1];
  let dirty = true;

  function compute() {
    shape = ground(steep.value);
    const limit = fades.checked ? gone.value : 90;
    const flat = decalSection(new Float64Array(shape.flat()), at, new Float64Array([1.9, depth.value]), fades.checked ? 0.6 * limit : 90, limit, STEPS);
    center = [flat[0], flat[1]];
    up = [flat[2], flat[3]];
    points = [];
    for (let i = 4; i < flat.length; i += 6) {
      const [x, y, way, u, left, wide] = flat.subarray(i, i + 6);
      points.push({ x, y, way, u, left, wide });
    }
    explain();
    dirty = true;
  }

  function explain() {
    // The side is the piece between the second and the third corner.
    const [a, b] = [Math.hypot(shape[1][0] - shape[0][0], 0), SIDE];
    const side = points.filter(({ way, u }) => way > a + 0.02 && way < a + b - 0.02 && u >= 0);
    const seen = points.filter(({ u, left }) => u >= 0 && left > 0.02);
    const most = seen.reduce((max, { wide }) => Math.max(max, wide), 0);
    const [dx, dy] = [shape[2][0] - shape[1][0], shape[2][1] - shape[1][1]];
    const angle = (Math.acos(Math.max(-1, Math.min(1, (-dy * up[0] + dx * up[1]) / SIDE))) * 180) / Math.PI;
    const left = side.length ? side.reduce((sum, p) => sum + p.left, 0) / side.length : 0;
    out.set({
      angle: `${Math.round(angle)}°`,
      stretch: most > 200 ? "no end" : `× ${digits(most, 3)}`,
      left: side.length ? `${Math.round(100 * left)} %` : "not in the box",
    });
    if (!side.length) say("The side is not in the box. Drag the orange dot to move the decal along the ground.");
    else if (angle > 90) say("The side faces away from the decal. It gets nothing, or the picture would show up on the back of things.");
    else if (left < 0.02) say(`At ${Math.round(angle)}°, the fade has removed the picture from the side. It ends there, and nothing gets smeared.`);
    else if (angle > 55) say(`The light grazes the side at ${Math.round(angle)}°. A stripe that is 1 wide in the picture gets 1 / cos ${Math.round(angle)}° = ${digits(1 / Math.cos((angle * Math.PI) / 180), 3)} long there. Switch the fade on.`);
    else say("On ground that looks at the decal, every stripe keeps its width. Make the side steeper.");
  }

  const ink = (u) => (Math.min(BANDS - 1, Math.floor(u * BANDS)) % 2 ? colors.s1 : mix(colors.s1, colors.stage, 0.62));

  /** Draws a row of points with the color of their stripe, as long as color and opacity stay the same. */
  function strip(c, list, place, width) {
    Object.assign(c, { lineCap: "butt", lineJoin: "round", lineWidth: width });
    let look = "";
    for (let i = 1; i < list.length; i++) {
      const [p, q] = [list[i - 1], list[i]];
      const hidden = p.u < 0 || q.u < 0 || p.left <= 0;
      const [color, opacity] = [ink(0.5 * (p.u + q.u)), Math.ceil(16 * p.left) / 16];
      const next = hidden ? "" : `${color} ${opacity}`;
      if (next !== look) {
        if (look) c.stroke();
        if (next) {
          Object.assign(c, { strokeStyle: color, globalAlpha: opacity });
          c.beginPath();
          c.moveTo(...place(p));
        }
        look = next;
      }
      if (next) c.lineTo(...place(q));
    }
    if (look) c.stroke();
    c.globalAlpha = 1;
  }

  function draw() {
    dirty = view.dirty = false;
    view.clear();
    const { context: c } = view;
    const on = (x, y) => view.project([x, y, 0]).slice(0, 2);
    const scale = view.scale;
    const right = [up[1], -up[0]];
    /** A point of the box: `u` along the picture and `h` above the ground, in half depths. */
    const inBox = (u, h) => on(
      center[0] + right[0] * 1.9 * (u - 0.5) + up[0] * 0.5 * depth.value * h,
      center[1] + right[1] * 1.9 * (u - 0.5) + up[1] * 0.5 * depth.value * h,
    );

    // The ground.
    const [, low] = shape[2];
    c.beginPath();
    shape.forEach(([x, y], i) => (i ? c.lineTo(...on(x, y)) : c.moveTo(...on(x, y))));
    c.lineTo(...on(shape[3][0], Math.min(low, 0) - 0.3));
    c.lineTo(...on(-3.4, Math.min(low, 0) - 0.3));
    c.closePath();
    c.fillStyle = mix(colors.shape, colors.stage, 0.45);
    c.fill();

    // The box, and the light that goes through the edges of the stripes.
    c.beginPath();
    for (const [u, h] of [[0, 1], [1, 1], [1, -1], [0, -1]]) c.lineTo(...inBox(u, h));
    c.closePath();
    c.fillStyle = fade(colors.s2, 0.08);
    c.fill();
    c.strokeStyle = colors.s2;
    c.lineWidth = 1.5;
    c.setLineDash([6, 4]);
    c.stroke();
    c.setLineDash([]);
    for (let i = 0; i <= BANDS; i++) {
      // The light ends at the ground, where the point with the same place in the picture is.
      const u = i / BANDS;
      const first = points.reduce((best, p) => (p.left > 0 && Math.abs(p.u - u) < 0.006 && (!best || height(p) > height(best)) ? p : best), null);
      const end = first ? on(first.x, first.y) : inBox(u, -1);
      stroke(c, [inBox(u, 1), end], fade(colors.s2, 0.55), 1);
    }

    // The slide on top, the ground that it paints, and both once more laid flat.
    const slide = 0.5 * SLIDE * scale;
    const [sx, sy] = [up[0] * slide, -up[1] * slide];
    const picture = Array.from({ length: BANDS * 4 + 1 }, (_, i) => ({ u: i / (BANDS * 4), left: 1 }));
    strip(c, picture, ({ u }) => inBox(u, 1).map((v, k) => v + [sx, sy][k]), SLIDE * scale);
    strip(c, points, ({ x, y }) => on(x, y), 9);

    const painted = points.filter(({ u }) => u >= 0);
    const size = Math.max(11, Math.min(13, 0.09 * view.width / 4));
    letters(c, "The picture", ...on(-2.95, STRIP + 0.2), { align: "left", size, color: colors["ink-2"] });
    strip(c, picture, ({ u }) => on(-2.95 + 1.9 * u, STRIP), 0.17 * scale);
    if (painted.length) {
      const start = painted[0].way;
      const long = painted.at(-1).way - start;
      const squeeze = Math.min(1, 3.6 / long);
      letters(c, "On the ground, laid flat", ...on(-0.65, STRIP + 0.2), { align: "left", size, color: colors["ink-2"] });
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      const [x, y] = on(-0.65, STRIP + 0.085);
      c.strokeRect(x, y, long * squeeze * scale, 0.17 * scale);
      strip(c, painted, ({ way }) => on(-0.65 + (way - start) * squeeze, STRIP), 0.17 * scale);
    }
    view.dot([...center, 0], 7, colors.s2);
    view.flush();
  }

  const height = ({ x, y }) => (x - center[0]) * up[0] + (y - center[1]) * up[1];

  draggable(view, () => [{
    at: [...center, 0],
    reach: 60,
    move: ([x, y]) => {
      const total = points.at(-1).way;
      const nearest = points.reduce((best, p) => (Math.hypot(p.x - x, p.y - y) < Math.hypot(best.x - x, best.y - y) ? p : best));
      // Near a corner, a little more to one side, so that the normal is clear. The ends are out of sight.
      at = Math.max(1.4, Math.min(total - 1.4, nearest.way)) / total;
      compute();
    },
  }]);
  // A little to the left of the edge, so that the box reaches over it.
  at = 3.35 / (3.75 + SIDE + 3.4);
  compute();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
    },
  };
}
