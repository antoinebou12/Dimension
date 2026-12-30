// GJK and EPA on flat shapes: the shapes on the left, their Minkowski difference on the right.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { hull2d, vectors } from "../math.js";
import { report } from "../uml.js";

const A = [[-0.9, -0.5], [0.2, -0.85], [0.95, -0.1], [0.45, 0.8], [-0.6, 0.65]];
const SHAPES = {
  triangle: { name: "Triangle", points: [[-0.75, -0.5], [0.8, -0.35], [-0.1, 0.8]], radius: 0 },
  box: { name: "Box", points: [[-0.7, -0.45], [0.7, -0.45], [0.7, 0.45], [-0.7, 0.45]], radius: 0 },
  ball: { name: "Ball (a point with a radius)", points: [[0, 0]], radius: 0.6 },
  pill: { name: "Capsule (a segment with a radius)", points: [[-0.6, 0], [0.6, 0]], radius: 0.35 },
};

export function mount(root, { Shape }) {
  const row = document.createElement("div");
  row.className = "pair";
  root.append(row);
  const cells = [0, 1].map(() => row.appendChild(document.createElement("div")));
  cells.forEach((c) => (c.className = "panel"));
  const title = (cell, text) => {
    const el = document.createElement("h3");
    el.textContent = text;
    cell.append(el);
  };
  title(cells[0], "The shapes");
  title(cells[1], "Their difference, A minus B");
  const shapes = new View(stage(cells[0], "Shapes A and B, which you can drag"), { flat: true, fit: [2.6, 2.1] });
  const space = new View(stage(cells[1], "The Minkowski difference and the simplex of GJK"), { flat: true, fit: [3.4, 2.75] });
  legend(root, [["s1", "A, and corners picked from the difference"], ["s2", "B"], ["s3", "Answer: closest points, or the way out"]]);
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const second = bar.select("Shape B", Object.entries(SHAPES).map(([k, s]) => [k, s.name]), "triangle", () => solve());
  const turn = bar.slider("Turn B", { min: 0, max: 360, value: 60, format: (v) => `${v}°` }, () => solve());
  bar.button("Show an overlap", () => ((at.a = [-0.45, 0.1, 0]), (at.b = [0.45, 0.2, 0]), solve(), steps.go(0), steps.play()));
  bar.button("Show a gap", () => ((at.a = [-1.2, -0.3, 0]), (at.b = [1.2, 0.5, 0]), solve(), steps.go(0), steps.play()));
  const numbers = readouts(root, { result: "Result", gjk: "GJK steps", epa: "EPA steps" });

  const at = { a: [-1.2, -0.3, 0], b: [1.2, 0.5, 0] };
  let dirty = true;
  let state = null;

  draggable(shapes, () => [
    { at: at.a, reach: 70, move: (p) => ((at.a = p), solve()) },
    { at: at.b, reach: 70, move: (p) => ((at.b = p), solve()) },
  ]);

  const place = (points, center, angle) => {
    const [s, c] = [Math.sin(angle), Math.cos(angle)];
    return points.map(([x, y]) => [center[0] + c * x - s * y, center[1] + s * x + c * y]);
  };

  function solve() {
    const spec = SHAPES[second.value];
    const pa = place(A, at.a, 0);
    const pb = place(spec.points, at.b, (turn.value * Math.PI) / 180);
    const flat = (points) => points.flatMap(([x, y]) => [x, y, 0]);
    // EPA needs volume, so it gets the same outlines as tall prisms. Their sides stay vertical,
    // and the way out therefore lies in the plane.
    const prism = (points) => [-4, 4].flatMap((z) => points.flatMap(([x, y]) => [x, y, z]));
    const [a, b] = [Shape.hull(flat(pa), 0), Shape.hull(flat(pb), spec.radius)];
    const d = a.distance(b);
    const trace = a.gjkTrace(b);
    const simplices = [];
    for (let i = 0; i < trace.length; i += 1 + 3 * trace[i]) simplices.push(vectors(trace, i + 1, trace[i]));
    const core = Shape.hull(flat(pb), 0);
    const inside = a.distance(core)[0] === 0;
    const polytopes = [];
    let contact = [];
    if (inside) {
      const [ta, tb] = [Shape.hull(prism(pa), 0), Shape.hull(prism(pb), 0)];
      const flatEpa = ta.epaTrace(tb);
      for (let i = 0; i < flatEpa.length; ) {
        const count = flatEpa[i];
        const corners = vectors(flatEpa, i + 3, 3 * count);
        const k = flatEpa[i + 1];
        polytopes.push({ outline: hull2d(corners), face: hull2d(corners.slice(3 * k, 3 * k + 3)), distance: flatEpa[i + 2] });
        i += 3 + 9 * count;
      }
      contact = [...ta.contact(tb, 0)];
      ta.free();
      tb.free();
    } else if (d[0] === 0) {
      contact = [...a.contact(b, 0)];
    }
    const difference = hull2d(pa.flatMap((p) => pb.map((q) => [p[0] - q[0], p[1] - q[1]])));
    [a, b, core].forEach((s) => s.free());
    const depth = contact.length ? -Math.min(...contact.filter((_, i) => i >= 3 && (i - 3) % 7 === 6)) + (inside ? spec.radius : 0) : 0;
    state = { pa, pb, spec, d, simplices, polytopes, contact, difference, inside, depth };
    numbers.set({
      result: d[0] > 0 ? `${digits(d[0])} m apart` : `${digits(depth)} m deep`,
      gjk: simplices.length,
      epa: polytopes.length,
    });
    const max = simplices.length + polytopes.length + 1;
    steps.setMax(max, max);
    dirty = true;
  }

  function outline(view, points, radius, color, fill) {
    const p = points.map(([x, y]) => [x, y, 0]);
    if (radius > 0) {
      view.capsule(p[0], p.at(-1), radius, color, { alpha: 0.35 });
      view.line(p[0], p.at(-1), color, 3);
      p.forEach((q) => view.dot(q, 4, color));
    } else {
      view.polygon(p, { fill: fade(color, fill), stroke: color, width: 2 });
    }
  }

  function draw() {
    const { pa, pb, spec, d, simplices, polytopes, contact, difference, inside, depth } = state;
    const step = steps.step;
    const last = step === steps.step && step === simplices.length + polytopes.length + 1;

    const [searching, pushing] = [step >= 1 && step <= simplices.length, step > simplices.length && !last];
    report("gjk", ...(searching ? (step === 1 ? ["first"] : ["corner", "near"]) : pushing ? ["side", "push"] : last ? [inside ? "depth" : "gap"] : []));

    shapes.clear();
    outline(shapes, pa, 0, colors.s1, 0.3);
    outline(shapes, pb, spec.radius, colors.s2, 0.3);
    shapes.text(at.a, "A", { dx: 0, dy: 5, align: "center" });
    shapes.text(at.b, "B", { dx: 0, dy: spec.radius ? -14 : 5, align: "center" });
    if (last && d[0] > 0) {
      const [p, q] = [[...d.subarray(1, 4)], [...d.subarray(4, 7)]];
      shapes.line(p, q, colors.s3, 3, { lift: 5 });
      shapes.dot(p, 6, colors.s3, { lift: 6 });
      shapes.dot(q, 6, colors.s3, { lift: 6 });
    }
    if (last && contact.length) {
      const n = contact.slice(0, 2);
      const p = [contact[3], contact[4], 0];
      shapes.arrow(p, [-n[0] * depth, -n[1] * depth, 0], colors.s3, 3, 8);
      shapes.dot(p, 5, colors.s3, { lift: 9 });
    }
    shapes.flush();

    space.clear();
    if (difference.length > 2) space.polygon(difference.map(([x, y]) => [x, y, 0]), { fill: fade(colors.shape, 0.35), stroke: colors.shape, width: 1.5 });
    space.line([-9, 0, 0], [9, 0, 0], colors.line, 1, { lift: -5 });
    space.line([0, -9, 0], [0, 9, 0], colors.line, 1, { lift: -5 });
    if (spec.radius > 0) space.ball([0, 0, 0], spec.radius, colors.s2, { alpha: 0.35 });
    space.dot([0, 0, 0], 6, colors.ink, { lift: 20 });
    space.text([0, 0, 0], "origin", { dy: 20 });

    if (step >= 1 && step <= simplices.length) {
      const now = simplices[step - 1];
      space.polygon(hull2d(now).length > 2 ? hull2d(now).map(([x, y]) => [x, y, 0]) : now, { fill: fade(colors.s1, 0.2), stroke: colors.s1, width: 3, lift: 6 });
      now.forEach((p, i) => space.dot([p[0], p[1], 0], i === now.length - 1 ? 8 : 5, colors.s1, { lift: 8 }));
      say(step === 1
        ? "Start with any corner of the difference."
        : now.length === 1
          ? "This corner is the closest part so far. Next, look for the farthest corner in the direction of the origin."
          : now.length === 2
            ? "Two corners span a segment. The part of it closest to the origin tells where to look next."
            : "Three corners form a triangle. If the origin is inside, the shapes overlap. If not, the corner that does not help is dropped.");
    } else if (step > simplices.length && step <= simplices.length + polytopes.length) {
      const now = polytopes[step - simplices.length - 1];
      space.polygon(now.outline.map(([x, y]) => [x, y, 0]), { fill: fade(colors.s1, 0.16), stroke: colors.s1, width: 2, lift: 6 });
      space.polygon(now.face.map(([x, y]) => [x, y, 0]), { fill: fade(colors.s3, 0.25), stroke: colors.s3, width: 5, lift: 7 });
      now.outline.forEach(([x, y]) => space.dot([x, y, 0], 5, colors.s1, { lift: 8 }));
      say(`EPA: the green part of the border is closest to the origin, ${digits(now.distance)} m away. Next, push it outward as far as the difference allows.`);
    } else if (last) {
      if (d[0] > 0) {
        const [p, q] = [d.subarray(1, 4), d.subarray(4, 7)];
        const core = [p[0] - q[0], p[1] - q[1]];
        const size = Math.hypot(...core) || 1;
        const reach = (size + spec.radius) / size;
        space.line([0, 0, 0], [core[0] * reach, core[1] * reach, 0], colors.s3, 3, { lift: 9 });
        space.dot([core[0] * reach, core[1] * reach, 0], 6, colors.s3, { lift: 10 });
        say(`No corner is closer to the origin, so the search is over. The shapes are ${digits(d[0])} m apart, and mixing the last corners gives the closest points.`);
      } else {
        const n = contact.slice(0, 2);
        const reach = inside ? depth - spec.radius : -(spec.radius - depth);
        space.arrow([0, 0, 0], [n[0] * reach, n[1] * reach, 0], colors.s3, 3, 21);
        say(inside
          ? `The closest border is final. The shapes overlap by ${digits(depth)} m, and moving B along the arrow is the shortest way out.`
          : `The origin is outside, but closer than the radius. So only the rounding overlaps, by ${digits(depth)} m, and EPA is not needed.`);
      }
    } else {
      say("Press Play. GJK never builds the gray shape on the right. It is drawn only for you.");
    }
    space.flush();
  }

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || shapes.dirty || space.dirty) draw();
      dirty = shapes.dirty = space.dirty = false;
    },
  };
}
