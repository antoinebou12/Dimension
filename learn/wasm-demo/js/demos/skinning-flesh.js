// An arm that is shaken: its flesh comes too late, swings, and pushes itself away in the elbow.

import { View, colors } from "../view.js";
import { Stopwatch, caption, controls, digits, legend, millimeters, readouts, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";

const FRAME = 1 / 60;
const [LONG, RADIUS, BONE] = [0.3, 0.045, 0.01];
/** How far the arm goes up and down, and the way of the flesh that is drawn in the full color. */
const [LIFT, FAR] = [0.015, 0.02];
const radians = (degrees) => (degrees * Math.PI) / 180;

export function mount(root, { ArmLab }) {
  const canvas = stage(root, "A soft arm that is shaken up and down");
  const view = new View(canvas, { target: [0, 0.04, 0], fit: [0.24, 0.13], yaw: 0.25, pitch: 0.15 });
  const solids = new Solids(view);
  legend(root, [["shape", "Where a formula would put it"], ["s2", "Far from there"]]);
  const bar = controls(root);
  const stiffness = bar.slider("Stiffness of the flesh", { min: 2, max: 20, step: 1, value: 3, format: (v) => `${v} kPa` }, () => restart());
  const elbow = bar.slider("Elbow", { min: 0, max: 100, step: 10, value: 70, format: (v) => `${v}°` });
  const often = bar.slider("Shake", { min: 0, max: 8, step: 0.5, value: 4, format: (v) => `${v} times a second` });
  const feels = bar.toggle("The skin feels itself", true, () => world());
  const numbers = readouts(root, { far: "Farthest from the formula", volume: "Volume", time: "Computing time for a picture" });
  const say = caption(root);
  const watch = new Stopwatch();
  let lab, skin, gap, turn, phase;

  function world() {
    lab.setWorld(9.81, 10, feels.checked ? gap : 0);
  }

  function restart() {
    if (skin) solids.free(skin);
    lab?.free();
    lab = new ArmLab(LONG, RADIUS, BONE, 24, 14, 2, 1000 * stiffness.value);
    gap = lab.gap;
    world();
    skin = new ClothSkin(lab.skin(), lab.positions("flesh"), { half: 0.0004 });
    [turn, phase] = [0, 0];
  }

  function draw() {
    view.clear();
    solids.draw([{ mesh: skin, color: colors.shape, core: colors.s2 }]);
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      const goal = radians(elbow.value);
      turn += Math.max(-3 * FRAME, Math.min(3 * FRAME, goal - turn));
      phase += 2 * Math.PI * often.value * FRAME;
      lab.setPose(turn, 0, LIFT * Math.sin(phase));
      watch.run(() => lab.step(FRAME));
      const [flesh, formula] = [lab.positions("flesh"), lab.positions("dual")];
      const away = new Float32Array(flesh.length / 3);
      let far = 0;
      for (let i = 0; i < away.length; i++) {
        const way = Math.hypot(...[0, 1, 2].map((c) => flesh[3 * i + c] - formula[3 * i + c]));
        far = Math.max(far, way);
        away[i] = Math.min(1, way / FAR);
      }
      skin.move(flesh, away);
      draw();
      numbers.set({ far: millimeters(far), volume: `${(100 * lab.volume("flesh")).toFixed(0)} %`, time: `${digits(watch.value, 2)} ms` });
      say(often.value
        ? "The bones move at once, and the flesh follows when it is pulled. Soft flesh swings slowly. When you shake it as fast as it likes to swing, it swings the most."
        : feels.checked
          ? "The arm rests, and the flesh hangs down a little. In a bent elbow, the skin of both sides lies on itself."
          : "Without the last rule, the skin of the forearm goes into the one of the upper arm.");
    },
  };
}
