// The same slice with three rules for which winding numbers count as inside.

import { View, colors, mix } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { percent } from "../mesh.js";
import { drawSlice, join, labelSpots, numberColor, plain, stretches, tag } from "../winding.js";

const RULES = [
  { id: "nonzero", name: "Not zero", keeps: (n) => n !== 0, note: "Every part adds material, even one that is inside out. This library uses this rule, and so does Solidean." },
  { id: "positive", name: "Above zero", keeps: (n) => n > 0, note: "A part that is inside out only takes away." },
  { id: "odd", name: "Odd", keeps: (n) => n % 2 !== 0, note: "Overlaps become holes, also known as the even-odd rule." },
];
const [HIGH, ROWS] = [0.95, 150];

export function mount(root, { TriMesh, Winding }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = RULES.map((rule) => {
    const cell = h("div", {}, h("h3", {}, rule.name));
    row.append(cell);
    const view = new View(stage(cell, `The parts that count as inside with the rule: ${rule.name}`, "low"), { flat: true, fit: [1.85, HIGH] });
    const numbers = readouts(cell, { kept: "Area that counts as inside" });
    cell.append(h("p", {}, rule.note));
    return { rule, view, numbers };
  });
  const bar = controls(root);
  const move = bar.slider("Move the ball on the left", { min: -0.4, max: 1.2, step: 0.05, value: 0, format: (v) => plain(v.toFixed(2)) }, () => build());
  let slice = [];
  let dirty = true;

  function build() {
    const ball = (radius, x) => {
      const middle = TriMesh.ball(radius, 3);
      const moved = middle.moved([x, 0, 0]);
      middle.free();
      return moved;
    };
    const mesh = join(TriMesh, [
      { mesh: TriMesh.cuboid([0.95, 0.75, 0.75]) },
      { mesh: ball(0.58, -1 + move.value) },
      { mesh: ball(0.58, 1), inward: true },
    ]);
    const rays = new Winding(mesh, 0);
    slice = stretches(rays.rows(-HIGH, HIGH, ROWS), -HIGH, HIGH, ROWS);
    rays.free();
    mesh.free();
    const area = (keeps) => slice.reduce((sum, s) => sum + (keeps(s.number) ? s.x1 - s.x0 : 0), 0);
    const all = area(() => true);
    for (const { rule, numbers } of lanes) numbers.set({ kept: percent(area(rule.keeps) / all) });
    dirty = true;
  }

  function draw() {
    const spots = labelSpots(slice);
    for (const { rule, view } of lanes) {
      view.clear();
      drawSlice(view, slice, (n) => (rule.keeps(n) ? numberColor(n) : mix(numberColor(n), colors.stage, 0.86)));
      for (const { number, at } of spots) tag(view, at, plain(number), { color: rule.keeps(number) ? numberColor(number) : colors.line });
      view.flush();
    }
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || lanes.some(({ view }) => view.dirty)) draw();
      dirty = false;
      for (const { view } of lanes) view.dirty = false;
    },
  };
}
