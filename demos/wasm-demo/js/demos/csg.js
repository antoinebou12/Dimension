// Union, intersection and difference of two meshes, in the steps of `CsgCut`.

import { View, colors, mix } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { vectors } from "../math.js";
import { count, split } from "../mesh.js";

const OPS = [["union", "Union"], ["intersection", "Intersection"], ["difference", "Difference"]];
const PARTS = {
  union: "The union keeps every part that is outside of the other shape.",
  intersection: "The intersection keeps every part that is inside of the other shape.",
  difference: "The difference keeps the first shape where it is outside, and the second one where it is inside. That part is turned around and becomes the wall of the hole.",
};

export function mount(root, { TriMesh, duck }) {
  // Small triangles, because the picture sorts them by distance.
  const quarter = [Math.SQRT1_2, Math.SQRT1_2, 0, 0];
  const SHAPES = {
    ball: () => [TriMesh.cuboid([0.8, 0.8, 0.8]).remesh(0.22, 4), TriMesh.ball(0.85, 3), [0.5, 0.45, 0.5]],
    duck: () => [duck(24).moved([0, -0.3, 0]), TriMesh.cylinder(0.33, 1.3, 32).remesh(0.17, 4), [-0.1, 0, 0]],
    rings: () => [TriMesh.ring(0.85, 0.27, 40, 18), TriMesh.ring(0.85, 0.27, 40, 18).turned(quarter), [0.4, 0, 0]],
  };
  const op = choice(root, "Operation", OPS, "difference", () => (steps.go(4), show()));
  const { left, right } = split(root);
  const view = new View(stage(left, "Two solid shapes that are combined"), { fit: [1.9, 1.35], yaw: 0.6, pitch: 0.45 });
  legend(left, [["s1", "First shape"], ["s2", "Second shape"]]);
  const steps = player(left, { label: "Step", interval: 1.6, onChange: () => show() });
  const say = caption(left);
  const volumes = barChart(right, { title: "Volume", onSelect: (i) => ((op.value = OPS[i][0]), steps.go(4)) });
  const bar = controls(right);
  bar.select("Shapes", [["ball", "Box and ball"], ["duck", "Duck and rod"], ["rings", "Two rings"]], "ball", (name) => pick(name));
  const move = bar.slider("Move the second one", { min: -1.5, max: 1.5, step: 0.05, value: 0, format: (v) => v.toFixed(2) }, () => build());
  const numbers = readouts(right, { pieces: "Triangles after cutting", open: "Open edges of the result" });
  let shapes = [];
  let cut = null;
  let dirty = true;

  function pick(name) {
    shapes = SHAPES[name]();
    build();
  }

  function build() {
    const [a, b, at] = shapes;
    const second = b.moved([at[0] + move.value, at[1], at[2]]);
    const both = a.cut(second);
    cut = {
      points: vectors(both.positions()),
      corners: both.corners(),
      sides: both.sides(),
      lines: both.lines(),
      results: Object.fromEntries(OPS.map(([name]) => {
        const mesh = both[name]();
        const { volume, openEdges: open } = mesh;
        mesh.free();
        return [name, { volume, open }];
      })),
    };
    both.free();
    second.free();
    steps.setMax(4);
    show();
  }

  function show() {
    if (!cut) return;
    volumes.update(OPS.map(([id, name]) => ({ name, value: cut.results[id].volume, active: id === op.value })));
    numbers.set({ pieces: count(cut.sides.length), open: cut.results[op.value].open });
    const line = cut.lines.length / 2;
    say([
      line ? "Two closed shapes that overlap." : "Two closed shapes whose surfaces do not touch.",
      line ? `Find every pair of triangles that cross. Together they give a line of ${count(line)} pieces.` : "No triangles cross, so there is no line and nothing to cut.",
      line ? "Cut these triangles along the line. Now no triangle is half inside and half outside." : "Without a line, all triangles stay as they are.",
      line
        ? "The line divides both shapes into parts. One test for each part tells whether it is inside of the other shape. Here you see the inner parts."
        : "Each shape is one part. One test tells whether it is inside of the other shape. Here you see the inner parts, if there are any.",
      PARTS[op.value],
    ][steps.step]);
    dirty = true;
  }

  /** Color of a piece, or null to leave it out. */
  function paint(i, step) {
    const second = cut.sides[i] & 1;
    const inside = Boolean(cut.sides[i] & 2);
    const color = second ? colors.s2 : colors.s1;
    if (step === 2) {
      const fresh = [0, 1, 2].some((k) => cut.corners[3 * i + k] >= cut.first);
      return fresh ? color : mix(color, colors.stage, 0.65);
    }
    if (step === 3) return inside ? color : null;
    if (step < 4) return color;
    const wanted = { union: !inside, intersection: inside, difference: second ? inside : !inside }[op.value];
    return wanted ? color : null;
  }

  function draw() {
    const step = steps.step;
    // Vertices on the line come last.
    cut.first ??= cut.lines.length ? Math.min(...cut.lines) : Infinity;
    view.clear();
    const { points, corners, sides, lines } = cut;
    const turned = step === 4 && op.value === "difference";
    const list = turned ? corners.slice() : corners;
    if (turned) sides.forEach((side, i) => side & 1 && ([list[3 * i + 1], list[3 * i + 2]] = [list[3 * i + 2], list[3 * i + 1]]));
    view.mesh(points, list, colors.s1, { colorOf: (i) => paint(i, step) });
    if (step === 3) view.mesh(points, corners, colors.s1, { colorOf: (i) => (sides[i] & 2 ? null : sides[i] & 1 ? colors.s2 : colors.s1), alpha: 0.12, edges: false });
    if (step >= 1) for (let i = 0; i < lines.length; i += 2) view.line(points[lines[i]], points[lines[i + 1]], colors.ink, step === 4 ? 1.5 : 2.5, { lift: step === 1 ? 5 : 0.06 });
    view.flush();
  }

  pick("ball");
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
