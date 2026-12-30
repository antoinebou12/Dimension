// PCA by hand: turn a line through a cloud, or tilt a plane in space, until the shadows are as far apart
// as possible.

import { View, colors, draggable, fade, mix } from "../../demos/js/view.js";
import { barChart, lineChart } from "../../demos/js/chart.js";
import { caption, choice, controls, h, readouts, stage } from "../../demos/js/ui.js";
import { blend, plus, times } from "../linear/space.js";
import { blob, generator } from "./points.js";
import { cross, inner, measure, percent, switched, unit } from "./cloud.js";

const COUNT = 60;
const DEGREES = 180 / Math.PI;
/** Half the length of the line, and the length of the arrow at the plane. */
const REACH = 3.4;
/** The best line counts as found from this close, in degrees. */
const CLOSE = 2.5;

/** Puts a cloud that lies along the axes into a direction of its own. */
const lean = (points) => points.map(([x, y, z]) => {
  const [a, b] = z === undefined ? [0.55, 0] : [0.6, 0.5];
  const [p, q] = [Math.cos(a) * x - Math.sin(a) * y, Math.sin(a) * x + Math.cos(a) * y];
  return z === undefined ? [p, q] : [Math.cos(b) * p - Math.sin(b) * z, q, Math.sin(b) * p + Math.cos(b) * z];
});

const EXAMPLES = {
  long: { name: "Stretched",
    flat: (r) => lean(blob(r, [0, 0], [1.9, 0.5], COUNT)),
    solid: (r) => lean(blob(r, [0, 0, 0], [1.7, 1, 0.22], COUNT)) },
  round: { name: "Round",
    flat: (r) => blob(r, [0, 0], [1.15, 1.15], COUNT),
    solid: (r) => blob(r, [0, 0, 0], [1.1, 1.1, 1.1], COUNT) },
  curved: { name: "Curved",
    flat: (r) => Array.from({ length: COUNT }, (_, i) => {
      const [t, wide] = [(4.4 * i) / COUNT - 0.6, 2.3 + 0.35 * (r() - 0.5)];
      return [wide * Math.cos(t), wide * Math.sin(t) - 0.5];
    }),
    solid: (r) => Array.from({ length: 2 * COUNT }, (_, i) => {
      const t = (9.5 * i) / (2 * COUNT) + 2;
      return [0.24 * t * Math.cos(t), 3.4 * (r() - 0.5), 0.24 * t * Math.sin(t)];
    }) },
  groups: { name: "Two groups",
    flat: (r) => lean([...blob(r, [0, 0.75], [1.7, 0.2], COUNT / 2), ...blob(r, [0, -0.75], [1.7, 0.2], COUNT / 2)]),
    solid: (r) => lean([...blob(r, [0, 0, 0.7], [1.5, 1.2, 0.12], COUNT / 2), ...blob(r, [0, 0, -0.7], [1.5, 1.2, 0.12], COUNT / 2)]) },
};

export function mount(root, lib) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, e]) => [id, e.name]), "long", () => load());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const space = switched(left, "A cloud of points with a line or a plane, and the shadows of the points on it", () => load());
  const { view } = space;
  const say = caption(left);
  const row = controls(left);
  const angle = row.slider("Angle", { min: 0, max: 180, value: 120, format: (v) => `${v}°` }, (v) => turnTo(v / DEGREES));
  const turn = row.slider("Turn", { min: -180, max: 180, value: 0, format: (v) => `${v}°` }, () => face());
  const tilt = row.slider("Tilt", { min: 0, max: 180, value: 0, format: (v) => `${v}°` }, () => face());
  const best = row.button("Best line", () => (goal = { t: 0 }));
  const numbers = readouts(right, { kept: "Kept", most: "Best possible" });
  right.append(h("h3", {}, "The photo"));
  const photo = new View(stage(right, "Only the shadows: what is left of the points", "photo-stage"), { flat: true, fit: [4, 3] });
  const shares = barChart(right, { title: "Share of the spread", format: percent });
  const curve = h("div");
  right.append(curve);
  const chart = lineChart(curve, { title: "Spread for each angle", x: "Angle", y: "Spread", height: 190 });

  let points = [];
  let cloud = null;
  /** The axes of the photo: one on the line, or two on the plane. */
  let axes = [];
  /** The way to the best line, after a click on the button. */
  let goal = null;
  let dirty = true;

  const flatten = (p) => axes.map((axis) => inner(axis, plus(p, cloud.mean, -1)));
  const shadow = (p) => flatten(p).reduce((sum, s, i) => plus(sum, axes[i], s), cloud.mean);
  const normal = () => cross(axes[0], axes[1]);

  function load() {
    const { flat } = space;
    points = EXAMPLES[example.value][flat ? "flat" : "solid"](generator(17));
    goal = null;
    axes = flat ? [[Math.cos(2.1), Math.sin(2.1)]] : aligned(unit([0.75, -0.6, 0.2]), [0.6, 0.75, 0]);
    for (const [slider, on] of [[angle, flat], [turn, !flat], [tilt, !flat]]) slider.input.closest(".control").hidden = !on;
    best.textContent = flat ? "Best line" : "Best plane";
    curve.hidden = !flat;
    space.goal = null;
    run();
  }

  /** The axes of a plane with a normal, with the first one as close to `like` as possible. */
  function aligned(n, like) {
    let first = plus(like, n, -inner(like, n));
    if (Math.hypot(...first) < 1e-3) first = cross(n, Math.abs(n[0]) < 0.8 ? [1, 0, 0] : [0, 1, 0]);
    first = unit(first);
    return [first, cross(n, first)];
  }

  function turnTo(a) {
    goal = null;
    axes = [[Math.cos(a), Math.sin(a)]];
    show();
  }

  /** The plane that the two sliders ask for. */
  function face() {
    goal = null;
    const [a, b] = [turn.value / DEGREES, tilt.value / DEGREES];
    axes = aligned([Math.sin(b) * Math.cos(a), Math.sin(b) * Math.sin(a), Math.cos(b)], axes[0]);
    show(false);
  }

  function run() {
    cloud?.free();
    cloud = measure(lib, points);
    if (space.flat) {
      const at = (deg) => cloud.along([Math.cos(deg / DEGREES), Math.sin(deg / DEGREES)]);
      chart.update({ series: [{ name: "Spread", color: "s2", points: Array.from({ length: 91 }, (_, i) => [2 * i, at(2 * i)]) }] });
    }
    show();
  }

  /** How far the line or the plane is from the best one, in degrees. */
  function off() {
    const { components } = cloud;
    const [a, b] = space.flat ? [axes[0], components[0]] : [normal(), components[2]];
    return Math.acos(Math.min(1, Math.abs(inner(a, b)))) * DEGREES;
  }

  function show(sliders = true) {
    dirty = true;
    const { flat } = space;
    const kept = axes.reduce((sum, axis) => sum + cloud.along(axis), 0) / cloud.total;
    const most = (cloud.spreads[0] + (flat ? 0 : cloud.spreads[1])) / cloud.total;
    numbers.set({ kept: percent(kept), most: percent(most) });
    shares.update([
      { name: flat ? "On the line" : "On the plane", value: kept, color: "s2" },
      { name: "Lost", value: 1 - kept, color: "muted" },
    ], { max: 1 });
    if (flat) {
      const degrees = (Math.atan2(axes[0][1], axes[0][0]) * DEGREES + 360) % 180;
      if (sliders) angle.value = Math.round(degrees);
      chart.update({ marker: degrees });
    } else if (sliders) {
      const n = normal();
      turn.value = Math.round(Math.atan2(n[1], n[0]) * DEGREES);
      tilt.value = Math.round(Math.acos(Math.max(-1, Math.min(1, n[2]))) * DEGREES);
    }
    say(describe(kept, most, off() < CLOSE));
  }

  function describe(kept, most, close) {
    const { flat } = space;
    const it = flat ? "line" : "plane";
    if (example.value === "round" && most - kept < 0.09) return `In a round cloud, all ${it}s are about equally good. A best one exists, but it says little, and a few other points would change it.`;
    if (!close) return `The shadows on this ${it} keep ${percent(kept)} of the spread. ${flat ? "Turn it at a ring, and look for the place where they are as far apart as possible." : "Drag the ring to look at the cloud from another side. The photo shows what is left of it."}`;
    const start = `No ${it} keeps more than this one, ${percent(most)}. `;
    if (example.value === "curved") return `${start}But the points follow a curve, and places that are far apart along it are close together in the photo. A straight ${it} cannot unroll it.`;
    if (example.value === "groups") return `${start}But both groups lie on top of each other in the photo. PCA does not know that you care about them.`;
    return start + (flat ? "This is the first component. The rest of the spread is along the second one, at a right angle." : "The first two components lie in it, and the third one is at a right angle to it.");
  }

  function colorOf(i) {
    if (example.value === "curved") {
      const t = (2 * i) / (points.length - 1);
      return t < 1 ? mix(colors.s1, colors.s3, t) : mix(colors.s3, colors.s2, t - 1);
    }
    return example.value === "groups" && i >= points.length / 2 ? colors.s3 : colors.s1;
  }

  /** The ends of the line, or the tip of the arrow at a right angle to the plane. */
  const rings = () => (space.flat ? [1, -1].map((s) => plus(cloud.mean, axes[0], s * REACH)) : [plus(cloud.mean, normal(), REACH)]);
  const found = () => off() < CLOSE && example.value !== "round";
  /** The first two components, each 1.3 standard deviations long. */
  const arrows = () => cloud.components.slice(0, 2).map((axis, i) => [axis, Math.max(0.5, 1.3 * Math.sqrt(cloud.spreads[i])), ["1st", "2nd"][i]]);

  function draw() {
    const { flat } = space;
    const { mean } = cloud;
    // In space, there is room for the plane in every position.
    const room = 1.12 * Math.max(REACH, ...points.map((p) => Math.hypot(...plus(p, mean, -1))));
    space.aim(flat ? [...points, [-3.9, -3.5], [3.9, 3.5]] : [0, 1, 2].flatMap((k) => [-1, 1].map((s) => mean.map((x, i) => x + (i === k ? s * room : 0)))), { least: 2 });
    space.start();
    if (flat) drawLine(mean);
    else drawPlane(mean);
    for (const p of rings()) space.handle(p, colors.s2);
    if (found()) for (const [axis, long, name] of arrows()) space.arrow(mean, plus(mean, axis, long), colors.ink, { name, width: 3.4, lift: 400 });
    space.finish();
    drawPhoto();
  }

  function drawLine(mean) {
    const [axis] = axes;
    const across = [-axis[1], axis[0]];
    space.ground({ names: ["", ""], numbers: false });
    space.wholeLine(across, inner(across, mean), colors.s2, 2.5, { lift: -30 });
    const wide = Math.sqrt(cloud.along(axis));
    space.line(plus(mean, axis, -wide), plus(mean, axis, wide), fade(colors.s2, 0.35), 15, { lift: -40 });
    points.forEach((p, i) => {
      const s = shadow(p);
      space.line(p, s, fade(colors.muted, 0.6), 1.2, { lift: -20 });
      space.dot(s, mix(colorOf(i), colors.stage, 0.25), { radius: 3.4, lift: 5 });
      space.dot(p, colorOf(i), { radius: 5.5, lift: 10 });
    });
  }

  function drawPlane(mean) {
    const n = normal();
    // Everything on the side of the eye is in front of the plane.
    const eye = view.fromView([0, 0, 1]);
    const near = Math.sign(inner(n, [eye[0], -eye[2], eye[1]])) || 1;
    const seen = points.map(flatten);
    const [wide, high] = [0, 1].map((i) => Math.max(1.8, 1.08 * Math.max(...seen.map((s) => Math.abs(s[i])))));
    const corner = (a, b) => plus(plus(mean, axes[0], a * wide), axes[1], b * high);
    space.polygon([corner(1, 1), corner(-1, 1), corner(-1, -1), corner(1, -1)], { fill: fade(colors.s2, 0.16), stroke: colors.s2, width: 2 });
    for (let k = -3; k <= 3; k++)
      for (const [a, b] of [[corner(k / 4, -1), corner(k / 4, 1)], [corner(-1, k / 4), corner(1, k / 4)]]) space.line(a, b, fade(colors.s2, 0.25), 1, { lift: 20 });
    points.forEach((p, i) => {
      const s = shadow(p);
      const side = Math.sign(inner(n, plus(p, mean, -1))) === near ? 200 : -200;
      space.line(p, s, fade(colors.muted, 0.55), 1.1, { lift: side });
      space.dot(s, mix(colorOf(i), colors.stage, 0.4), { radius: 3, lift: 60 });
      space.dot(p, colorOf(i), { radius: 5, lift: side + 20 });
    });
    const [tip] = rings();
    space.arrow(mean, tip, colors.s2, { width: 2.6, lift: near * 100 });
    space.label(space.pixel(tip, 0, -22), "Camera", colors.ink);
  }

  function drawPhoto() {
    const { flat } = space;
    photo.canvas.classList.toggle("line-photo", flat);
    const seen = points.map(flatten);
    const wide = 1.12 * Math.max(2.6, ...seen.map((p) => Math.abs(p[0])));
    const high = flat ? 0.6 : 1.12 * Math.max(1.6, ...seen.map((p) => Math.abs(p[1])));
    photo.fit = [wide, high];
    photo.scale = Math.min(photo.width / 2 / wide, photo.height / 2 / high);
    photo.clear();
    if (flat) photo.line([-99, 0, 0], [99, 0, 0], colors.s2, 2.5, { lift: -10 });
    if (!flat && found()) {
      for (const [axis, long, name] of arrows()) {
        const [a, b] = axes.map((v) => inner(v, axis) * long);
        photo.arrow([0, 0, 0], [a, b, 0], colors.ink, 3, 50);
        photo.text([a, b, 0], name);
      }
    }
    seen.forEach(([x, y = 0], i) => {
      const [px, py] = photo.project([x, y, 0]);
      photo.push(0, (c) => {
        c.beginPath();
        c.arc(px, py, flat ? 6 : 4.5, 0, 7);
        c.fillStyle = fade(colorOf(i), flat ? 0.55 : 0.85);
        c.fill();
      });
    });
    photo.flush();
  }

  const toView = (p) => (p.length > 2 ? [p[0], p[2], -p[1]] : [...p, 0]);
  const swing = ([x, y], side) => turnTo(Math.atan2(side * (y - cloud.mean[1]), side * (x - cloud.mean[0])));
  draggable(view, () => {
    const ends = rings().map((p, i) => ({ at: toView(p), reach: 30, move: (to, event) => (space.flat ? swing(to, i ? -1 : 1) : point(event, p)) }));
    if (!space.flat) return ends;
    return [...ends, ...points.map((p, i) => ({
      at: toView(p),
      reach: 16,
      move([x, y]) {
        goal = null;
        points[i] = [Math.max(-3.8, Math.min(3.8, x)), Math.max(-3.4, Math.min(3.4, y))];
        run();
      },
    }))];
  });

  /** The arrow of the plane goes to the place on its ball that is under the pointer. */
  function point(event, tip) {
    goal = null;
    const { origin, direction } = view.ray(event);
    const [from, way] = [[origin[0], -origin[2], origin[1]], unit([direction[0], -direction[2], direction[1]])];
    const middle = plus(cloud.mean, from, -1);
    const along = inner(middle, way);
    const rest = REACH ** 2 - (inner(middle, middle) - along ** 2);
    const places = (rest > 0 ? [-1, 1] : [0]).map((s) => plus(from, way, along + s * Math.sqrt(Math.max(0, rest))));
    const far = (p) => Math.hypot(...plus(p, tip, -1));
    const [place] = places.sort((a, b) => far(a) - far(b));
    axes = aligned(unit(plus(place, cloud.mean, -1)), axes[0]);
    show();
  }

  /** Goes to the best line or plane in a second. */
  function glide(dt) {
    const { components } = cloud;
    goal.from ??= axes;
    goal.t = Math.min(1, goal.t + dt);
    const t = goal.t * goal.t * (3 - 2 * goal.t);
    const toward = (a, b) => unit(blend(a, inner(a, b) < 0 ? times(b, -1) : b, t));
    if (space.flat) axes = [toward(goal.from[0], components[0])];
    else {
      const [a, b] = goal.from;
      axes = aligned(toward(cross(a, b), components[2]), toward(a, components[0]));
    }
    if (goal.t === 1) goal = null;
    show();
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (goal) glide(dt);
      const moved = space.tick(dt);
      if (dirty || moved || photo.dirty) draw();
      dirty = photo.dirty = false;
    },
  };
}
