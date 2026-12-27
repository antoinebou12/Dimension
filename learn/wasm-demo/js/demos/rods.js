// Two hands twist a rubber rod until it jumps out of line and winds around itself.

import { View } from "../view.js";
import { Stopwatch, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { RUBBER, RodScene } from "../rod-scene.js";
import { clamp } from "../math.js";

const FRAME = 1 / 60;
const TURN = 2 * Math.PI;
const [LONG, PIECES, RADIUS] = [0.4, 72, 0.004];
/** Turns in a second, and meters in a second. */
const [FASTEST_TURN, FASTEST_WAY] = [1.5, 0.1];
/** A round rod with clamped ends stays straight up to the angle 8.987 (1 + Poisson's ratio). */
const LIMIT = (8.987 * (1 + RUBBER[1])) / TURN;

export function mount(root, { RodLab }) {
  const canvas = stage(root, "A rubber rod between two hands. When it is twisted too much, it makes loops that wind around each other.");
  const view = new View(canvas, { fit: [0.24, 0.13], yaw: 0.25, pitch: 0.3 });
  const solids = new Solids(view);
  legend(root, [["s1", "Rod"], ["s2", "A line painted on it"]]);
  const bar = controls(root);
  const turns = bar.slider("Turns of the right hand", { min: 0, max: 10, step: 0.5, value: 7 });
  const apart = bar.slider("Distance of the hands", { min: 40, max: 100, step: 5, value: 75, format: (v) => `${v} %` });
  bar.button("Let go", () => letGo());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { turns: "Turns that went in", twist: "Still twisted", writhe: "Turned into loops", sum: "Both together", time: "Computing time for a picture" });
  const say = caption(root);
  const watch = new Stopwatch();
  const last = PIECES;
  let scene, turned, held;

  function restart() {
    scene?.free();
    const lab = RodLab.straight(LONG, PIECES, RADIUS, RUBBER);
    scene = new RodScene(lab, solids, RADIUS);
    lab.setWorld(0, 4, true);
    for (const point of [0, 1, last - 1, last]) lab.hold(point, [0, 0, 0]);
    lab.grip(0, [0, 0, 0]);
    lab.nudge(0.02);
    [turned, held] = [0, true];
  }

  function letGo() {
    held = false;
    for (const point of [last - 1, last]) scene.lab.hold(point);
    scene.lab.grip(last - 1);
  }

  /** The right hand turns and moves on, but not faster than a hand would. */
  function hand() {
    const { lab } = scene;
    const more = clamp(turns.value - turned, -FASTEST_TURN * FRAME, FASTEST_TURN * FRAME);
    lab.grip(last - 1, [(more * TURN) / FRAME, 0, 0]);
    turned += more;
    const now = scene.points()[last][0];
    const way = (apart.value / 100 - 0.5) * LONG - now;
    const speed = clamp(way / FRAME, -FASTEST_WAY, FASTEST_WAY);
    for (const point of [last - 1, last]) lab.hold(point, [speed, 0, 0]);
  }

  function draw() {
    view.clear();
    solids.draw([scene.item()]);
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      if (held) hand();
      watch.run(() => scene.lab.step(FRAME));
      draw();
      const [twist, writhe] = [scene.lab.twist(), scene.lab.writhe()];
      numbers.set({
        turns: held ? digits(turned, 3) : "let go",
        twist: twist.toFixed(2),
        writhe: writhe.toFixed(2),
        sum: (twist + writhe).toFixed(2),
        time: `${digits(watch.value, 2)} ms`,
      });
      say(!held
        ? "Without a hand, the free end turns back, and the rod is straight again. Rubber forgets nothing of its shape at rest."
        : Math.abs(writhe) > 0.6
          ? "The rod has made loops. A loop bends it, but takes a turn out of the twist, and bending is cheaper. The coils push each other away, or they would go through each other."
          : `Up to ${LIMIT.toFixed(2)} turns, the rod can stay straight. That number does not depend on its length or thickness.`);
    },
  };
}
