// Two cuts through the elbow: across the arm for the candy paper, and along the arm for the bulge.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { percent } from "../mesh.js";

/** In the order of `Way::ALL` in Rust. */
const WAYS = ["Linear blending", "Spherical blend", "Dual quaternions", "Twist and bend", "Bulge-free", "Delta mush", "Centers of rotation", "Direct delta mush"];
/** The same numbers as in `SkinLab::new` with a radius. */
const [RADIUS, RINGS, AROUND] = [0.045, 49, 24];
const JOINT = (RINGS - 1) / 2;
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;
const CIRCLE = Array.from({ length: 73 }, (_, i) => [RADIUS * Math.cos((i * Math.PI) / 36), RADIUS * Math.sin((i * Math.PI) / 36), 0]);

export function mount(root, { SkinLab }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const panel = (title, label, options) => {
    const place = h("div", {}, h("h3", {}, title));
    pair.append(place);
    return new View(stage(place, label, "low"), { flat: true, ...options });
  };
  const across = panel("Cut across the elbow, seen along the arm", "The ring of skin at the elbow while the forearm twists. Both bones send each point to another place.", { fit: [0.066, 0.056] });
  const along = panel("Cut along the arm, seen from the side", "The outline of the arm while the elbow bends, with a circle around the joint", { target: [0, 0.03, 0], fit: [0.15, 0.11] });
  legend(root, [["muted", "Where the upper arm sends the skin"], ["s2", "Where the forearm sends it"], ["s1", "What the method makes out of it"]]);
  const bar = controls(root);
  const way = bar.select("Method", WAYS.map((name, i) => [String(i), name]), "0", () => show());
  const twist = bar.slider("Twist the forearm", { min: 0, max: 175, step: 5, value: 140, format: degrees }, () => show());
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 130, step: 5, value: 110, format: degrees }, () => show());
  const numbers = readouts(root, { ring: "Radius of the ring", outside: "Outside of the elbow", inside: "Inside of the elbow" });
  const say = caption(root);

  const lab = new SkinLab(RADIUS);
  let [ring, sides] = [null, null];

  const pick = (flat, i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
  /** The ring at the joint, seen along the arm. */
  const circle = (flat) => Array.from({ length: AROUND }, (_, k) => pick(flat, JOINT * AROUND + k)).map(([, y, z]) => [z, y, 0]);
  /** The outside and the inside of the arm, where the plane of the picture cuts it. */
  const outline = (flat) => [AROUND / 2, 0].map((k) => Array.from({ length: RINGS }, (_, r) => pick(flat, r * AROUND + k)).map(([x, y]) => [x, y, 0]));

  function show() {
    const id = Number(way.value);
    lab.setPose(0, radians(twist.value));
    ring = { result: circle(lab.show(id)), bones: [circle(lab.sent(0)), circle(lab.sent(1))] };
    lab.setPose(radians(elbow.value), 0);
    sides = { result: outline(lab.show(id)), bones: [outline(lab.sent(0)), outline(lab.sent(1))] };
    const mean = ring.result.reduce((sum, p) => sum + Math.hypot(p[0], p[1]), 0) / AROUND / RADIUS;
    const [outside, inside] = sides.result.map((line) => Math.hypot(line[JOINT][0], line[JOINT][1]) / RADIUS);
    numbers.set({ ring: percent(mean), outside: percent(outside), inside: percent(inside) });
    say(text(id, mean, outside));
    [across.dirty, along.dirty] = [true, true];
  }

  function text(id, left, outside) {
    if (id === 0) {
      return left < 0.6
        ? "Each point goes to the middle of the straight line between its two places. The lines pass close to the bone, so the ring gets small. At 180° it is a single point."
        : "Each point goes to the middle of the straight line between its two places. With a small twist, this line stays close to the circle.";
    }
    if (left < 0.9) return "Smoothing pulls the ring back to the outside, but it starts from the thin skin of linear blending. So a part of the radius stays lost.";
    if (outside > 0.97 && elbow.value > 60) return "The ring keeps its size, because all points move on circles. But at the elbow, the same circles keep the skin as far out as it was, and the outside looks swollen next to the arm.";
    return "The ring keeps its size, and the outside of the elbow lies inside of the dashed circle.";
  }

  function drawAcross() {
    across.clear();
    const { result, bones } = ring;
    across.polygon(result, { fill: fade(colors.s1, 0.16), lift: -1 });
    across.path([...result, result[0]], colors.s1, 3, { lift: 3 });
    across.path(CIRCLE, colors.muted, 1.2, { dash: [4, 5] });
    across.dot([0, 0, 0], 9, colors.shape);
    for (let k = 0; k < AROUND; k += 2) {
      const [a, b] = [bones[0][k], bones[1][k]];
      const first = k === 2;
      across.line(a, b, fade(first ? colors.ink : colors.muted, first ? 0.9 : 0.35), first ? 2 : 1);
      if (!first) continue;
      across.dot(a, 5, colors.muted, { lift: 4 });
      across.dot(b, 5, colors.s2, { lift: 4 });
      across.dot(result[k], 7, colors.s1, { lift: 5 });
    }
    across.flush();
  }

  function drawAlong() {
    along.clear();
    const turn = radians(elbow.value);
    along.line([-0.28, 0, 0], [0, 0, 0], colors.shape, 10);
    along.line([0, 0, 0], [0.28 * Math.cos(turn), 0.28 * Math.sin(turn), 0], colors.shape, 10);
    along.path(CIRCLE, colors.muted, 1.2, { dash: [4, 5] });
    // Each bone only sends its own half to a good place.
    sides.bones.forEach((lines, bone) => {
      const color = bone ? colors.s2 : colors.muted;
      for (const line of lines) along.path(bone ? line.slice(JOINT) : line.slice(0, JOINT + 1), fade(color, 0.8), 1.5, { dash: [5, 5] });
    });
    along.polygon([...sides.result[0], ...[...sides.result[1]].reverse()], { fill: fade(colors.s1, 0.12), lift: -2 });
    for (const line of sides.result) along.path(line, colors.s1, 3, { lift: 3 });
    const [a, b, middle] = [sides.bones[0][0][JOINT], sides.bones[1][0][JOINT], sides.result[0][JOINT]];
    along.line(a, b, colors.ink, 2, { lift: 4 });
    along.dot(a, 5, colors.muted, { lift: 5 });
    along.dot(b, 5, colors.s2, { lift: 5 });
    along.dot(middle, 7, colors.s1, { lift: 6 });
    along.flush();
  }

  function draw() {
    drawAcross();
    drawAlong();
  }

  show();
  return {
    redraw: draw,
    frame() {
      if (!across.dirty && !along.dirty) return;
      [across.dirty, along.dirty] = [false, false];
      draw();
    },
  };
}
