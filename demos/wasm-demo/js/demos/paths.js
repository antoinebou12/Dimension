// A curve through a few points. One cart keeps its speed, the other one only counts points.

import { View, colors, draggable, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";

const POINTS = [[-4.3, -1.2], [-3.4, 1.2], [-2.7, 1.5], [-0.4, -1.4], [2.6, -0.9], [3.2, 1.3], [4.4, 0.4]];
const blend = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const CURVES = [["straight", "Straight"], ["smooth", "Smooth"], ["loose", "Loose"]];
const TEXTS = {
  straight: "With straight lines, the cart has to turn at once in every corner.",
  smooth: "The curve goes through every point, and its direction never jumps.",
  loose: "The curve only comes near the points. In return, even its curvature never jumps.",
};

export function mount(root, { PathRoute }) {
  const curve = choice(root, "Curve", CURVES, "smooth", () => load());
  const view = new View(stage(root, "A curve through points, with two carts that drive along it"), { flat: true, fit: [5, 2.3] });
  const say = caption(root);
  const row = controls(root);
  const closed = row.toggle("Closed", false, () => load());
  const speed = row.slider("Speed", { min: 0.5, max: 6, step: 0.1, value: 2.5, format: (v) => `${v.toFixed(1)} m/s` });
  row.button("Add a point", () => add());
  row.button("Start again", () => {
    points = POINTS.map((p) => [...p]);
    load();
  });
  const out = readouts(root, { length: "Length", even: "Blue cart", uneven: "Orange cart", points: "Points" });

  let points = POINTS.map((p) => [...p]);
  let route = null;
  let line = [];
  let way = 0;
  let dirty = true;
  let moving = !matchMedia("(prefers-reduced-motion: reduce)").matches;

  function load() {
    route?.free();
    route = new PathRoute(new Float32Array(points.flatMap(([x, y]) => [x, y, 0])), curve.value, closed.checked);
    line = groups(route.line(), 3);
    out.set({ length: `${route.length.toFixed(2)} m`, points: points.length });
    say(TEXTS[curve.value]);
    dirty = true;
  }

  function add() {
    if (points.length >= 14) return;
    const gaps = points.slice(1).map((p, i) => Math.hypot(p[0] - points[i][0], p[1] - points[i][1]));
    const widest = gaps.indexOf(Math.max(...gaps));
    points.splice(widest + 1, 0, blend(points[widest], points[widest + 1], 0.5));
    load();
  }

  /** The place that comes from counting points: the same time for every piece, long or short. */
  function counted(share) {
    const place = Math.min(share, 0.999999) * (line.length - 1);
    const i = Math.floor(place);
    return blend(line[i], line[i + 1], place - i);
  }

  function cart(at, ahead, color) {
    const [dx, dy] = [ahead[0], ahead[1]].map((v) => v / (Math.hypot(ahead[0], ahead[1]) || 1));
    const corner = (a, b) => [at[0] + a * dx - b * dy, at[1] + a * dy + b * dx, 0];
    view.polygon([corner(0.24, 0), corner(0.1, 0.14), corner(-0.22, 0.14), corner(-0.22, -0.14), corner(0.1, -0.14)],
      { fill: color, stroke: colors.stage, width: 1.5, lift: 6 });
  }

  function draw() {
    const share = way / route.length;
    const [even, uneven] = [route.at(way), counted(share)];
    view.clear();
    strokePath(view, points.map(([x, y]) => [x, y, 0]), colors.muted, 1.2, { dash: [4, 5] });
    strokePath(view, line, fade(colors.ink, 0.8), 7, { lift: 1 });
    strokePath(view, line, colors.stage, 3.5, { lift: 2 });
    points.forEach(([x, y], i) => view.dot([x, y, 0], 7, i ? colors.ink : colors.s3, { lift: 4 }));
    const next = counted(Math.min(1, share + 1e-3));
    const back = counted(Math.max(0, share - 1e-3));
    const pace = Math.hypot(next[0] - back[0], next[1] - back[1]) / ((Math.min(1, share + 1e-3) - Math.max(0, share - 1e-3)) * route.length);
    cart(uneven, [next[0] - back[0], next[1] - back[1]], colors.s2);
    cart(even, route.direction(way), colors.s1);
    view.flush();
    out.set({ even: `${speed.value.toFixed(1)} m/s`, uneven: `${(speed.value * pace).toFixed(1)} m/s` });
  }

  draggable(view, () => points.map(([x, y], i) => ({
    at: [x, y, 0],
    reach: 26,
    move([a, b]) {
      points[i] = [Math.max(-4.8, Math.min(4.8, a)), Math.max(-2.1, Math.min(2.1, b))];
      load();
    },
  })));
  load();
  way = 0.2 * route.length;
  return {
    redraw: draw,
    frame(dt) {
      if (moving) way = (way + speed.value * dt) % route.length;
      if (moving || dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
