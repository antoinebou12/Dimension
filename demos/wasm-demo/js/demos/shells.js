// A rubber dome that is turned inside out: a thick one jumps back, and a thin one stays.

import { View, colors, mix } from "../view.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";

const FRAME = 1 / 60;
const [RADIUS, RINGS] = [0.03, 9];
/** The dome jumps within a few milliseconds, so the picture starts much slower than the flight. */
const [SNAP, FLIGHT, SNAP_TIME] = [1 / 40, 1 / 6, 0.012];

export function mount(root, { ShellLab }) {
  const canvas = stage(root, "A small rubber dome on a table, seen in slow motion", "tall");
  const view = new View(canvas, { target: [0, 0.028, 0], fit: [0.075, 0.05], yaw: 0.4, pitch: 0.22 });
  const solids = new Solids(view);
  const bar = controls(root);
  const thickness = bar.slider("Thickness", { min: 1, max: 6, step: 0.5, value: 5, format: (v) => `${v} mm` }, () => restart());
  const rise = bar.slider("Height of the dome", { min: 6, max: 18, step: 1, value: 12, format: (v) => `${v} mm` }, () => restart());
  bar.button("Turn it inside out", () => restart());
  const numbers = readouts(root, { shape: "Shape", best: "Highest jump", bend: "Stiffness against bending", time: "Time" });
  const say = caption(root);
  let lab, skin, time, best, side, wait, low;

  function restart() {
    if (skin) solids.free(skin);
    lab?.free();
    const thick = thickness.value / 1000;
    lab = ShellLab.dome(RADIUS, rise.value / 1000, RINGS, [2e6, 0.45, 1100, thick, Infinity, 0]);
    lab.setWorld(9.81, 1, 0);
    lab.turnInsideOut(0.0005);
    const positions = lab.positions();
    skin = new ClothSkin(lab.triangles(), positions, { half: thick / 2, rim: true });
    [time, best, side, wait] = [0, 0, -1, 0.5];
    low = measure(positions)[1];
  }

  /** The height of the middle of the dome above its edge, and the mean height of all points. */
  function measure(positions) {
    const count = positions.length / 3;
    let sum = 0;
    for (let i = 0; i < count; i++) sum += positions[3 * i + 1];
    return [positions[1] - positions[3 * count - 2], sum / count];
  }

  function draw() {
    view.clear();
    view.floor(0.08, 0.02);
    // The program only knows the middle of the sheet, so the picture is half a thickness higher.
    solids.draw([{ mesh: skin, place: [0, skin.half, 0], color: mix(colors.s2, colors.stage, 0.1), core: mix(colors.s1, colors.stage, 0.1) }], { shadows: true });
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      wait -= FRAME;
      if (wait <= 0) {
        const step = FRAME * (time < SNAP_TIME ? SNAP : FLIGHT);
        lab.step(step);
        time += step;
      }
      const positions = lab.positions();
      const [bulge, height] = measure(positions);
      if (bulge > 0) side = 1;
      best = Math.max(best, height - low);
      skin.move(positions);
      draw();
      numbers.set({
        shape: side > 0 ? "jumped back" : "inside out",
        best: `${digits(100 * best, 2)} cm`,
        bend: `${digits(1000 * lab.bendingStiffness(), 2)} N·mm`,
        time: `${digits(1000 * time, 3)} ms`,
      });
      say(side > 0
        ? "The bent edge wants to be flat again, and it wins. The rim hits the table so fast that the dome jumps, like the toy. The picture is 40 times slower than real life, and the flight 6 times."
        : time > 0.03
          ? "It stays inside out. To go back, it would first have to be stretched, and a thin sheet can not pay for that with the little energy of its bend. Both shapes are at rest."
          : "The dome was made as a hat, and was pushed through to a bowl. Orange was outside, and blue inside.");
    },
  };
}
