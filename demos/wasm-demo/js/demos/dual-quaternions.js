// An arm in space, and the ways that its points take between two bones: straight lines or circles.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";
import { barChart } from "../chart.js";

/** Places in `Way::ALL` in Rust. */
const WAYS = [["0", "Mean of places"], ["2", "Mean of movements"], ["4", "Without the bulge"]];
const PARTS = ["Turn w", "Turn x", "Turn y", "Turn z", "Shift w", "Shift x", "Shift y", "Shift z"];
/** Points in each ring of the skin, and how much of the arm counts for the volume. */
const [AROUND, RINGS, REACH] = [20, 49, 0.09];
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;

export function mount(root, { SkinLab, blendPoint, dualMean }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A bent and twisted arm. One ring of its skin shows the way of each point from one bone to the other. Drag to look from another side.", "tall"), { target: [0.02, 0.05, 0], fit: [0.29, 0.24], yaw: 0.55, pitch: 0.3 });
  legend(left, [["s1", "Mean of movements"], ["s2", "Mean of places"]]);
  const say = caption(left);
  const way = choice(right, "What the skin follows", WAYS, "2", () => update());
  const bar = controls(right);
  const twist = bar.slider("Twist the forearm", { min: 0, max: 175, step: 5, value: 150, format: degrees }, () => update());
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 130, step: 5, value: 40, format: degrees }, () => update());
  const share = bar.slider("Ring that listens to the forearm by", { min: 0, max: 100, step: 5, value: 50, format: (v) => `${v} %` }, () => update());
  const chart = barChart(right, { title: "The mean of both bones as eight numbers", format: (x) => x.toFixed(2) });
  const numbers = readouts(right, { length: "Length before dividing", angle: "So this ring turns by", volume: "Volume around the elbow" });

  const lab = new SkinLab();
  const solids = new Solids(view);
  const rest = lab.show(0);
  const shares = lab.shares();
  const mesh = new ClothSkin(lab.triangles(), rest, { half: 0.0004 });
  let [ring, ways] = [0, []];

  function update() {
    const [bend, turn, part] = [radians(elbow.value), radians(twist.value), share.value / 100];
    lab.setPose(bend, turn);
    // The ring whose share is the closest one.
    ring = Array.from({ length: RINGS }, (_, i) => i).reduce((best, i) => (Math.abs(shares[i * AROUND] - part) < Math.abs(shares[best * AROUND] - part) ? i : best), 0);
    const own = shares[ring * AROUND];
    const tint = Float32Array.from(shares, (_, i) => (Math.floor(i / AROUND) === ring ? 1 : 0));
    mesh.move(lab.show(Number(way.value)), tint);
    ways = Array.from({ length: AROUND / 2 }, (_, k) => {
      const i = 3 * (ring * AROUND + 2 * k);
      const point = rest.subarray(i, i + 3);
      const all = Array.from({ length: 25 }, (_, j) => blendPoint(point, bend, turn, j / 24));
      const mean = blendPoint(point, bend, turn, own);
      return { straight: [all[0].subarray(0, 3), all[0].subarray(3, 6)], round: all.map((a) => a.subarray(9, 12)), at: [mean.subarray(6, 9), mean.subarray(9, 12)] };
    });
    const mean = dualMean(bend, turn, own);
    // The second half is in meters, so show it in centimeters.
    chart.update(PARTS.map((name, i) => ({ name, value: mean[i] * (i < 4 ? 1 : 100), color: i < 4 ? "s1" : "s3" })), { max: 1 });
    numbers.set({ length: mean[8].toFixed(3), angle: degrees(Math.round((mean[9] * 180) / Math.PI)), volume: percent(lab.volume(REACH)) });
    say(way.value === "0"
      ? "Now the skin follows the straight orange lines. They cut through the inside of the arm, and the ring gets small."
      : way.value === "4" && elbow.value > 60
        ? "The points still move on circles, but none of them may get farther away from its bone than at rest. So the outside of the elbow stays flat."
        : "All points of the ring take the same turn, so they move on blue circles and keep their distances. That is why the ring stays round.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const skin = mix(colors.shape, colors.stage, 0.25);
    solids.draw([{ mesh, color: skin, core: way.value === "0" ? colors.s2 : colors.s1 }]);
    for (const { straight, round, at } of ways) {
      view.path(straight, fade(colors.s2, 0.65), 1.5, { lift: 100, dash: [5, 4] });
      view.path(round, fade(colors.s1, 0.75), 2, { lift: 101 });
      view.dot(at[0], 4, colors.s2, { lift: 102 });
      view.dot(at[1], 4, colors.s1, { lift: 103 });
    }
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
