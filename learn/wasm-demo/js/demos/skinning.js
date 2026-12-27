// One arm with two bones, and three ways to move its skin.

import { View, colors } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";
import { clamp } from "../math.js";

const FRAME = 1 / 60;
const ARM = [0.3, 0.04, 0.012, 26, 16, 2, 5e3];
const WAYS = { linear: "Mean of places", dual: "Mean of movements", flesh: "Flesh with mass" };
const APART = 0.37;
/** Radians in a second. */
const FASTEST = 3;
const radians = (degrees) => (degrees * Math.PI) / 180;

export function mount(root, { ArmLab }) {
  const canvas = stage(root, "The same bent and twisted arm three times, with the skin moved in three ways", "low");
  const view = new View(canvas, { target: [0, 0.03, 0], fit: [0.57, 0.17], yaw: 0, pitch: 0.12 });
  const solids = new Solids(view);
  legend(root, [["s1", "Listens to the upper arm"], ["s2", "Listens to the forearm"]]);
  const bar = controls(root);
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 130, step: 5, value: 0, format: (v) => `${v}°` });
  const twist = bar.slider("Twist the forearm", { min: -175, max: 175, step: 5, value: 165, format: (v) => `${v}°` });
  const numbers = readouts(root, Object.fromEntries(Object.entries(WAYS).map(([id, name]) => [id, `Volume: ${name.toLowerCase()}`])));
  const say = caption(root);

  const lab = new ArmLab(...ARM);
  lab.setWorld(0, 10, lab.gap);
  const triangles = lab.skin();
  const shares = lab.shares();
  const skins = Object.keys(WAYS).map((way) => new ClothSkin(triangles, lab.positions(way), { half: 0.0004 }));
  const now = [0, 0];

  function draw() {
    view.clear();
    solids.draw(skins.map((mesh, i) => ({ mesh, place: [(i - 1) * APART, 0, 0], color: colors.s1, core: colors.s2 })));
    const names = view.width < 500 ? ["Places", "Movements", "Flesh"] : Object.values(WAYS);
    names.forEach((name, i) => view.text([(i - 1) * APART, -0.075, 0], name, { dx: 0, dy: 0, align: "center", color: colors["ink-2"] }));
    view.flush();
  }

  return {
    redraw: draw,
    frame() {
      [elbow, twist].forEach((slider, i) => (now[i] += clamp(radians(slider.value) - now[i], -FASTEST * FRAME, FASTEST * FRAME)));
      lab.setPose(now[0], now[1], 0);
      lab.step(FRAME);
      const volumes = {};
      Object.keys(WAYS).forEach((way, i) => {
        skins[i].move(lab.positions(way), shares);
        volumes[way] = `${(100 * lab.volume(way)).toFixed(0)} %`;
      });
      draw();
      numbers.set(volumes);
      const [bent, twisted] = [Math.abs(elbow.value), Math.abs(twist.value)];
      say(twisted > 100
        ? "On the left, the arm looks like the paper around a candy. A point that both bones send to opposite sides lands in the middle, on the bone. The other two keep the arm round."
        : bent > 70
          ? "On the left, the elbow gets thin. In the middle it is round, but both sides of the skin go through each other. On the right, the flesh is squeezed out of the fold, and keeps its volume."
          : "With small angles, all three look the same. That is why games use the simplest one for most of the body.");
    },
  };
}
