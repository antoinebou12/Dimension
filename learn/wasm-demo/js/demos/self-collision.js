// The same loose knot twice: one rope feels itself and gets tight, and the other one falls apart.

import { View, colors } from "../view.js";
import { Stopwatch, controls, digits, h, millimeters, readouts, stage } from "../ui.js";
import { RopeScene, pullRope } from "../rope-scene.js";
import { Solids } from "../solids.js";

const FRAME = 1 / 60;
const [PIECE, RADIUS, MASS] = [0.03, 0.015, 0.2];
const LANES = [[true, "The rope feels itself", "s1"], [false, "The rope does not feel itself", "s2"]];

export function mount(root, { RopeLab, looseKnot }) {
  const knot = looseKnot(PIECE, 0.1, 0.018, 0.1);
  const last = knot.length / 3 - 1;
  const lanes = LANES.map(([feels, name, color]) => {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    root.append(cell);
    const canvas = stage(cell, `A knot that two hands pull tight. ${name}. You can pull it, too.`, "low");
    const view = new View(canvas, { fit: [0.5 * last * PIECE + 0.12, 0.22], yaw: 0, pitch: 0.3 });
    const numbers = readouts(cell, { span: "Distance of the ends", depth: "Deepest overlap", touching: "Pieces that touch", time: "Computing time for a picture" });
    const lane = { feels, color, view, numbers, solids: new Solids(view), watch: new Stopwatch(), scene: null };
    pullRope(view, () => lane.scene, 4);
    return lane;
  });
  const bar = controls(root);
  const pull = bar.slider("Pull at the ends", { min: 0, max: 6, step: 0.5, value: 3, format: (v) => `${v} N` }, () => settings());
  const friction = bar.slider("Friction", { min: 0, max: 1, step: 0.1, value: 0.3 }, () => settings());
  bar.button("Start with a loose knot", () => restart());

  function settings() {
    for (const { feels, scene } of lanes) {
      scene.lab.setSurface(feels, friction.value);
      scene.lab.pull(0, [-9, 0, 0], pull.value);
      scene.lab.pull(last, [9, 0, 0], pull.value);
    }
  }

  function restart() {
    for (const lane of lanes) {
      lane.scene?.free();
      lane.scene = new RopeScene(RopeLab, lane.solids, knot, RADIUS, MASS);
      lane.scene.lab.setSteps(40, 1, 0.5);
      lane.scene.lab.setWorld(0);
      lane.watch.value = 0;
    }
    settings();
  }

  function draw({ view, solids, scene, color }) {
    view.clear();
    solids.draw([scene.item(colors[color])]);
    if (pull.value) {
      const points = scene.points();
      const way = 0.03 * pull.value;
      for (const [i, side] of [[0, -1], [last, 1]]) {
        const [x, y, z] = points[i];
        view.arrow([x + 1.5 * RADIUS * side, y, z], [way * side, 0, 0], colors.ink, 2);
      }
    }
    view.flush();
  }

  restart();
  return {
    redraw: () => lanes.forEach(draw),
    frame() {
      for (const lane of lanes) {
        lane.watch.run(() => lane.scene.lab.step(FRAME));
        draw(lane);
        const { lab } = lane.scene;
        lane.numbers.set({
          span: `${(100 * lab.span()).toFixed(1)} % of the rope`,
          depth: millimeters(Math.max(0, lab.deepestOverlap())),
          touching: lane.feels ? lab.contacts().length / 2 : "not asked",
          time: `${digits(lane.watch.value, 2)} ms`,
        });
      }
    },
  };
}
