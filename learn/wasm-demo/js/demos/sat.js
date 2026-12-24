// The 15 separating-axis tests of two boxes, one shadow at a time.

import { View, colors, draggable, fade } from "../view.js";
import { barChart } from "../chart.js";
import { caption, controls, digits, legend, player, stage } from "../ui.js";
import { add, axisAngle, dot, length, mulAdd, multiply, normalize, rotate, scale } from "../math.js";

const NAMES = [
  ...["x", "y", "z"].map((k) => `Blue face ${k}`),
  ...["x", "y", "z"].map((k) => `Orange face ${k}`),
  ...["x", "y", "z"].flatMap((a) => ["x", "y", "z"].map((b) => `Edges ${a} and ${b}`)),
];
const A = { center: [-0.75, 0, 0], half: [0.8, 0.55, 0.6] };
const B = { center: [0.85, 0.35, 0.1], half: [0.5, 0.75, 0.45] };

export function mount(root, { Shape }) {
  let dirty = true;
  const layout = document.createElement("div");
  layout.className = "main-side";
  root.append(layout);
  const left = document.createElement("div");
  const right = document.createElement("div");
  layout.append(left, right);
  const view = new View(stage(left, "Two boxes and their shadows on the current axis", "tall"), { fit: [3, 2.4], target: [0, -0.35, 0], yaw: 0.35, pitch: 0.35 });
  legend(left, [["s1", "Blue box"], ["s2", "Orange box, drag it"], ["s3", "Gap or contact"]]);
  const steps = player(left, { label: "Axis", interval: 0.6, onChange: () => (dirty = true) });
  const say = caption(left);
  const bars = barChart(right, {
    title: "Gap on each axis (negative = overlap)",
    format: (v) => digits(v, 2),
    onSelect: (i) => steps.go(i + 1),
  });
  const bar = controls(left);
  const turnB = bar.slider("Turn the orange box", { min: 0, max: 180, value: 35, format: (v) => `${v}°` }, () => (dirty = true));
  const tiltB = bar.slider("Tilt", { min: 0, max: 90, value: 30, format: (v) => `${v}°` }, () => (dirty = true));
  steps.setMax(16, 0);
  draggable(view, () => [{ at: B.center, reach: 60, move: (p) => (B.center = p) }]);

  const project = (box, q, axis) => {
    const middle = dot(box.center, axis);
    const r = [0, 1, 2].reduce((sum, k) => {
      const e = [0, 0, 0];
      e[k] = 1;
      return sum + box.half[k] * Math.abs(dot(rotate(q, e), axis));
    }, 0);
    return [middle - r, middle + r];
  };

  function draw() {
    const rad = Math.PI / 180;
    const qa = axisAngle([0, 1, 0], 0.25);
    const qb = multiply(axisAngle([0, 1, 0], turnB.value * rad), axisAngle([0, 0, 1], tiltB.value * rad));
    const [a, b] = [Shape.box(A.center, A.half, qa), Shape.box(B.center, B.half, qb)];
    const flat = a.satAxes(b);
    const contact = a.contact(b, 0);
    a.free();
    b.free();
    const tests = NAMES.map((name, i) => {
      const axis = [...flat.subarray(4 * i, 4 * i + 3)];
      const parallel = length(axis) < 0.5;
      return { name, axis, gap: parallel ? NaN : flat[4 * i + 3] };
    });
    const best = tests.reduce((x, t, i) => (Number.isFinite(t.gap) && t.gap > (tests[x]?.gap ?? -Infinity) ? i : x), -1);
    const step = steps.step;
    bars.update(tests.map((t, i) => ({
      name: t.name,
      value: i < step ? t.gap : NaN,
      empty: i < step ? "parallel" : "",
      color: t.gap > 0 ? "s3" : "s1",
      active: step === i + 1,
    })));

    view.clear();
    view.box(A.center, A.half, qa, colors.s1);
    view.box(B.center, B.half, qb, colors.s2);
    if (step >= 1 && step <= 15 && Number.isFinite(tests[step - 1].gap)) drawShadows(tests[step - 1], qa, qb);
    if (step === 16 && contact.length) {
      const normal = [...contact.subarray(0, 3)];
      for (let i = 3; i < contact.length; i += 7) {
        const p = [...contact.subarray(i, i + 3)];
        view.dot(p, 6, colors.s3, { lift: 90 });
        view.arrow(p, scale(normal, 0.55), colors.ink, 2.5, 90);
      }
    }
    view.flush();

    const apart = tests.findIndex((t) => t.gap > 0);
    if (step === 0) say("Press Play to test all 15 axes, or drag the orange box.");
    else if (step === 16) {
      const points = (contact.length - 3) / 7;
      say(contact.length
        ? `No axis shows a gap, so the boxes overlap. The smallest overlap is ${digits(-tests[best].gap)} m on “${tests[best].name}”. Pushing along it frees the boxes, and clipping leaves ${points} contact point${points === 1 ? "" : "s"}.`
        : `The boxes are apart. “${tests[apart].name}” already proved it, and the engine stops at the first gap.`);
    } else {
      const t = tests[step - 1];
      if (apart >= 0 && step - 1 > apart) say(`${t.name}: the engine does not test this axis, because “${tests[apart].name}” already showed a gap.`);
      else if (!Number.isFinite(t.gap)) say(`${t.name}: these edges are parallel, so the face tests already cover this direction.`);
      else if (t.gap > 0) say(`${t.name}: the shadows are ${digits(t.gap)} m apart. That is proof that the boxes do not touch.`);
      else say(`${t.name}: the shadows overlap by ${digits(-t.gap)} m. This axis proves nothing, so the search goes on.`);
    }
  }

  function drawShadows({ axis, gap }, qa, qb) {
    // Put the axis below the boxes: downward on the screen, but at a right angle to the axis.
    const down = view.fromView([0, -1, 0]);
    let away = mulAdd(down, axis, -dot(down, axis));
    if (length(away) < 0.2) away = view.fromView([1, 0, 0]);
    const base = scale(normalize(away), 1.85);
    const at = (t, lift = 0) => add(mulAdd(base, axis, t), scale(normalize(away), lift));
    view.line(at(-2.7), at(2.7), colors.muted, 1.5, { lift: 60 });
    for (const [box, q, color, lift] of [[A, qa, colors.s1, -0.07], [B, qb, colors.s2, 0.07]]) {
      const [from, to] = project(box, q, axis);
      view.line(at(from, lift), at(to, lift), color, 9, { lift: 70 });
      for (const end of [from, to]) view.line(at(end, lift), mulAdd(at(end), normalize(away), -1.2), fade(color, 0.5), 1.2, { dash: [4, 4], lift: 60 });
    }
    if (gap > 0) {
      const [, a] = project(A, qa, axis);
      const [b] = project(B, qb, axis);
      const [from, to] = a < b ? [a, b] : [project(B, qb, axis)[1], project(A, qa, axis)[0]];
      view.line(at(from), at(to), colors.s3, 5, { lift: 80 });
      view.text(at((from + to) / 2), "gap", { dx: 0, dy: 24, align: "center" });
    }
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
