// Each point of the skin turns around its own center: the middle of all skin that moves like it.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, legend, millimeters, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";

/** Places in `Way::ALL` in Rust. */
const WAYS = [["1", "The joint for all points"], ["6", "A center for each point"]];
/** Rings of the skin, points in each of them, the ring at the elbow, and what counts for the volume. */
const [RINGS, AROUND, JOINT, REACH] = [49, 20, 24, 0.09];
/** Centimeters between two rings. */
const APART = 56 / (RINGS - 1);
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;

export function mount(root, { SkinLab }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A bent arm with the centers around which its points turn. Drag to look from another side.", "tall"), { target: [0.02, 0.07, 0], fit: [0.27, 0.22], yaw: 0.35, pitch: 0.2 });
  legend(left, [["s3", "Skin that counts for the center of this point"], ["s2", "Centers"]]);
  const say = caption(left);
  const way = choice(right, "Turn around", WAYS, "6", () => update());
  const bar = controls(right);
  const place = bar.slider("Look at the skin at", { min: -9, max: 9, value: 2, format: (v) => `${(v * APART).toFixed(1)} cm from the elbow` }, () => update());
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 130, step: 5, value: 95, format: degrees }, () => update());
  const twist = bar.slider("Twist the forearm", { min: 0, max: 175, step: 5, value: 0, format: degrees }, () => update());
  const numbers = readouts(right, { shift: "Its center lies away from the joint by", far: "The point is away from its center by", volume: "Volume around the elbow" });

  const lab = new SkinLab();
  const solids = new Solids(view);
  const rest = lab.show(0);
  const home = lab.centers();
  const mesh = new ClothSkin(lab.triangles(), rest, { half: 0.0004 });
  let [points, centers, chosen] = [rest, home, 0];
  const at = (flat, i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
  const gap = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
  const single = () => way.value === "1";

  function update() {
    lab.setPose(radians(elbow.value), radians(twist.value));
    points = lab.show(Number(way.value));
    centers = lab.centers();
    // The point on the side that you see, a bit above the middle.
    chosen = (JOINT + place.value) * AROUND + 6;
    mesh.move(points, single() ? new Float32Array(points.length / 3) : lab.similar(chosen));
    const own = single() ? [0, 0, 0] : at(home, chosen);
    numbers.set({ shift: millimeters(gap(own, [0, 0, 0])), far: millimeters(gap(at(rest, chosen), own)), volume: percent(lab.volume(REACH)) });
    say(single()
      ? "All points turn around the joint. The ones that are farther up the arm are on a long lever then, and swing out too far."
      : Math.abs(place.value) > 6
        ? "Out here, nearly all of the point belongs to one bone. The skin that counts is a ring around the arm, and the center is in its middle."
        : "The green skin has nearly the same shares as this point, so it should move like it. The middle of the green skin is the center, and it lies on the axis of the arm.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    solids.draw([{ mesh, color: mix(colors.shape, colors.stage, 0.2), core: colors.s3 }]);
    const own = single() ? [0, 0, 0] : at(centers, chosen);
    if (!single()) for (let ring = JOINT - 9; ring <= JOINT + 9; ring++) view.dot(at(centers, ring * AROUND + 6), 3.5, fade(colors.s2, 0.7), { lift: 100, ring: false });
    const point = at(points, chosen);
    view.line(own, point, colors.ink, 2.5, { lift: 101 });
    view.dot(own, 7, colors.s2, { lift: 102 });
    view.dot(point, 7, colors.ink, { lift: 103 });
    view.text(own, "Center", { dx: 0, dy: 24, align: "center" });
    view.flush();
  }

  update();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
