// Two triangles with a shared edge: the forces of a stretched triangle, and of a bent hinge.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { add, cross, dot, length, normalize, scale, sub } from "../math.js";

const TRIANGLES = [[0, 1, 2], [1, 0, 3]];
const degrees = (x) => (x * Math.PI) / 180;

export function mount(root) {
  const pick = choice(root, "Which part of the sheet", [["bend", "The hinge bends"], ["stretch", "The triangles stretch"]], "bend", () => show());
  const canvas = stage(root, "Two triangles that share an edge, with arrows for the forces on their corners", "low");
  const view = new View(canvas, { target: [0, 0.15, 0], fit: [1.9, 0.95], yaw: 0.35, pitch: 0.55 });
  const bar = controls(root);
  const now = bar.slider("Angle now", { min: -100, max: 100, step: 5, value: 60, format: (v) => `${v}°` }, () => show());
  const rest = bar.slider("Angle at rest", { min: -100, max: 100, step: 5, value: 0, format: (v) => `${v}°` }, () => show());
  const size = bar.slider("Stretched by", { min: -25, max: 40, step: 5, value: 25, format: (v) => `${v} %` }, () => show());
  const numbers = readouts(root, { cost: "What it costs", grows: "If the sheet is twice as thick" });
  const say = caption(root);

  /** Two ends of the edge, and a corner on each side. */
  function corners() {
    const wide = pick.value === "bend" ? 1 : 1 + size.value / 100;
    const half = degrees(pick.value === "bend" ? now.value : 0) / 2;
    const [out, up] = [Math.cos(half) * wide, -Math.sin(half) * wide];
    return [[0, 0, -0.6], [0, 0, 0.6], [-out, up, 0], [out, up, 0]].map((p) => add(p, [0, 0.35, 0]));
  }

  /** How the angle of the hinge changes with each corner. The two ends share what is left. */
  function hinge([a, b, c, d]) {
    const edge = sub(b, a);
    const [first, second] = [cross(edge, sub(c, a)), cross(sub(d, a), edge)];
    const [onC, onD] = [first, second].map((n) => scale(n, -length(edge) / dot(n, n)));
    const [s, t] = [c, d].map((p) => dot(sub(p, a), edge) / dot(edge, edge));
    const mixed = (u, v) => add(scale(onC, u), scale(onD, v));
    return [mixed(s - 1, t - 1), mixed(-s, -t), onC, onD];
  }

  function forces(points) {
    if (pick.value === "bend") {
      const turn = degrees(now.value - rest.value);
      return hinge(points).map((way) => scale(way, -0.45 * turn));
    }
    // Both corners are pulled back to the edge, which is pulled in both directions.
    const pull = 2.4 * (size.value / 100);
    return [[0, 0, 0], [0, 0, 0], [pull, 0, 0], [-pull, 0, 0]];
  }

  function show() {
    const bend = pick.value === "bend";
    for (const [slider, on] of [[now, bend], [rest, bend], [size, !bend]]) slider.input.parentElement.hidden = !on;
    numbers.set(bend ? { cost: "½ · stiffness · (angle − angle at rest)²", grows: "8 times stiffer" } : { cost: "½ · stiffness · strain²", grows: "2 times stiffer" });
    say(!bend
      ? "Each triangle knows its shape at rest and pulls its corners back to it. This is the same as in a flat sheet, and it does not notice any fold."
      : now.value === rest.value
        ? "The hinge is at rest, so there is no force. A hat, a can and a folded letter are at rest with angles that are not zero."
        : "The two outer corners are pushed one way, and the edge between them the other way. All four forces together are zero, so a bent sheet does not start to fly.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    view.floor(1.6, 0.4, -0.6);
    const points = corners();
    for (const triangle of TRIANGLES) {
      const [a, b, c] = triangle.map((i) => points[i]);
      const normal = normalize(cross(sub(c, a), sub(b, a)));
      view.polygon([a, b, c], { fill: view.shade(mix(colors.s1, colors.stage, 0.25), normal), stroke: colors.stage });
    }
    view.line(points[0], points[1], colors.ink, 3, { lift: 1 });
    points.forEach((p, i) => {
      const force = forces(points)[i];
      if (length(force) > 0.02) view.arrow(p, force, colors.s2, 3, 2);
      view.dot(p, 4, colors.ink, { lift: 2 });
    });
    view.flush();
  }

  show();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
