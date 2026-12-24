// Closed-form contacts between balls, capsules and boxes.

import { View, colors, draggable } from "../view.js";
import { caption, choice, controls, legend, millimeters, readouts, stage } from "../ui.js";
import { add, axisAngle, length, multiply, rotate, scale } from "../math.js";

const PAIRS = {
  "box-box": ["Box and box", "Up to four points: the touching face is clipped against the face below it."],
  "sphere-box": ["Ball and box", "Move the center of the ball into the frame of the box and clamp it to the box. That is the closest point."],
  "capsule-box": ["Capsule and box", "The closest points of a segment and a box. If the capsule lies flat, both ends touch and there are two points."],
  "capsule-capsule": ["Capsule and capsule", "The closest points of two segments, then the radii. Parallel capsules get two points so that they do not roll off."],
  "sphere-capsule": ["Ball and capsule", "The closest point on the segment, then the two radii."],
  "sphere-sphere": ["Ball and ball", "The distance of the centers minus both radii. The cheapest test there is."],
};
const FLAT = axisAngle([0, 0, 1], Math.PI / 2);

export function mount(root, { Shape }) {
  const pair = choice(root, "Pair", Object.entries(PAIRS).map(([k, [name]]) => [k, name]), "box-box", () => (dirty = true));
  const view = new View(stage(root, "Two shapes with the contact points between them"), { fit: [2.7, 1.75], target: [0, 0.65, 0], yaw: 0.4, pitch: 0.3 });
  legend(root, [["s1", "Fixed shape"], ["s2", "Drag this one"], ["s3", "Contact points and direction"]]);
  const say = caption(root);
  const bar = controls(root);
  const tilt = bar.slider("Tilt", { min: -90, max: 90, value: 8, format: (v) => `${v}°` }, () => (dirty = true));
  const spin = bar.slider("Turn", { min: 0, max: 180, value: 30, format: (v) => `${v}°` }, () => (dirty = true));
  bar.button("Put it back", () => ((at = [0.25, 1.02, 0]), (dirty = true)));
  const numbers = readouts(root, { state: "State", gap: "Gap", points: "Points" });
  let at = [0.25, 1.02, 0];
  let dirty = true;
  draggable(view, () => [{ at, reach: 70, move: (p) => (at = p) }]);

  function make(kind, center, q, size, color) {
    if (kind === "box") {
      const half = size > 1 ? [1.1, 0.45, 0.8] : [0.5, 0.42, 0.42];
      return { shape: Shape.box(center, half, q), draw: () => view.box(center, half, q, color, { alpha: 0.75 }) };
    }
    if (kind === "sphere") {
      const radius = size > 1 ? 0.62 : 0.45;
      return { shape: Shape.sphere(center, radius), draw: () => view.ball(center, radius, color, { alpha: 0.75 }) };
    }
    const [radius, reach] = size > 1 ? [0.42, 0.95] : [0.3, 0.6];
    const along = rotate(multiply(q, FLAT), [0, reach, 0]);
    const [a, b] = [add(center, along), add(center, scale(along, -1))];
    return { shape: Shape.capsule(a, b, radius), draw: () => view.capsule(a, b, radius, color, { alpha: 0.75 }) };
  }

  function draw() {
    const [second, first] = pair.value.split("-");
    const rad = Math.PI / 180;
    const q = multiply(axisAngle([0, 1, 0], spin.value * rad), axisAngle([0, 0, 1], tilt.value * rad));
    const a = make(first, [0, 0.1, 0], [1, 0, 0, 0], 2, colors.s1);
    const b = make(second, at, q, 1, colors.s2);
    const contact = a.shape.contact(b.shape, 0.6);
    a.shape.free();
    b.shape.free();
    view.clear();
    a.draw();
    b.draw();
    const points = Math.max(0, (contact.length - 3) / 7);
    let gap = Infinity;
    if (points) {
      const normal = [...contact.subarray(0, 3)];
      for (let i = 3; i < contact.length; i += 7) {
        const [p, r] = [[...contact.subarray(i, i + 3)], [...contact.subarray(i + 3, i + 6)]];
        gap = Math.min(gap, contact[i + 6]);
        view.line(p, r, colors.s3, 3, { lift: 80 });
        view.dot(p, 5, colors.s3, { lift: 90 });
        view.dot(r, 5, colors.s3, { lift: 90 });
        if (length(normal) > 0.5) view.arrow(p, scale(normal, 0.6), colors.ink, 2.2, 85);
      }
    }
    view.flush();
    numbers.set({
      state: !points ? "far apart" : gap > 0 ? "close, not touching" : "overlapping",
      gap: points ? millimeters(gap) : "–",
      points,
    });
    say(PAIRS[pair.value][1]);
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
