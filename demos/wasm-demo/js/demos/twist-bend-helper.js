// A chain of five bones in space. A helper bone in the upper arm takes a part of the twist.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { add, normalize, scale, vectors } from "../math.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";

/** In the order of `RigWay::ALL` in Rust. */
const WAYS = [["0", "Linear blending"], ["1", "Dual quaternions"], ["2", "Bulge-free"]];
const NAMES = { Shoulder: "Shoulder", UpperArm: "Upper arm", UpperTwist: "Helper bone", Forearm: "Forearm", Hand: "Hand" };
/** Points in each ring of the skin. */
const AROUND = 18;
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;

export function mount(root, { RigLab }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "An arm with five bones and its skin. Drag to look from another side."), { target: [0.05, 0.22, 0], fit: [1.15, 0.72], yaw: 0.25, pitch: 0.25 });
  legend(left, [["s1", "Skin"], ["s2", "Helper bone"], ["s3", "Lines that are straight at rest"]]);
  const way = choice(right, "How the skin follows", WAYS, "0", () => update());
  const bar = controls(right);
  const twist = bar.slider("Turn the hand", { min: 0, max: 175, step: 5, value: 150, format: degrees }, () => update());
  const share = bar.slider("The helper bone takes", { min: 0, max: 100, step: 5, value: 50, format: (v) => `${v} %` }, () => update());
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 120, step: 5, value: 35, format: degrees }, () => update());
  const shoulder = bar.slider("Lift the arm", { min: -40, max: 50, step: 5, value: 10, format: degrees }, () => update());
  const numbers = readouts(right, { step: "Twist left for the elbow", thin: "Thinnest place of the skin" });
  const say = caption(right);

  const rig = new RigLab();
  const solids = new Solids(view);
  const names = rig.names().split(",");
  const first = rig.skin(0);
  const mesh = new ClothSkin(rig.triangles(), first, { half: 0.001 });
  const stripes = Float32Array.from({ length: first.length / 3 }, (_, i) => Number(i % (AROUND / 2) === 0));

  function update() {
    rig.setPose(radians(shoulder.value), radians(elbow.value), radians(twist.value), share.value / 100);
    mesh.move(rig.skin(Number(way.value)), stripes);
    const thin = rig.thinnest(Number(way.value));
    numbers.set({ step: degrees(Math.round((rig.twistStep() * 180) / Math.PI)), thin: percent(thin) });
    say(way.value !== "0"
      ? "Quaternions keep the arm round. The helper bone still helps: it spreads the twist over the upper arm."
      : thin < 0.6
        ? "Nearly all of the twist is in one place, and the skin gets thin there. Give a part of it to the helper bone."
        : "The helper bone takes a part of the twist. Now there are two places with a small twist, and linear blending can handle both.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    solids.draw([{ mesh, color: mix(colors.s1, colors.stage, 0.45), core: colors.s3 }]);
    const joints = vectors(rig.joints());
    for (let i = 0; i < names.length; i++) {
      const [a, b] = [joints[i], joints[i + 1]];
      const color = names[i] === "UpperTwist" ? colors.s2 : colors.ink;
      view.line(a, b, fade(color, 0.85), 5, { lift: 100 });
      view.dot(a, 6, color, { lift: 101 });
      const out = normalize([a[1] - b[1], b[0] - a[0], 0]);
      view.text(add(scale(add(a, b), 0.5), scale(out, i % 2 ? -0.21 : 0.21)), NAMES[names[i]], { dx: 0, dy: 4, align: "center", color });
    }
    view.dot(joints.at(-1), 5, colors.ink, { lift: 101 });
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
