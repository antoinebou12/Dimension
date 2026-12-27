// The same ribbon falls to the floor twice: once it feels itself, and once it does not.

import { View, colors, mix } from "../view.js";
import { Stopwatch, controls, digits, h, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin } from "../cloth-skin.js";

const [COLUMNS, ROWS, SPACING] = [14, 64, 0.02];
const FRAME = 1 / 60;
const SUBSTEPS = 12;
/** After this many seconds, the ribbon lies still. */
const DURATION = 5;

const whole = (n) => Math.round(n).toLocaleString("en-US");

export function mount(root, { ClothLab }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = [[true, "The cloth feels itself", "s1"], [false, "The cloth does not feel itself", "s2"]].map(([feels, name, color]) => {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    pair.append(cell);
    const view = new View(stage(cell, `A ribbon that falls to the floor. ${name}.`), { target: [0, 0.36, 0], fit: [0.44, 0.44], yaw: 0.75, pitch: 0.22 });
    const entries = { crossed: "Pairs that cut through each other", time: "Computing time for a picture" };
    if (feels) Object.assign(entries, { tested: "Distances measured with the table", all: "Distances without the table" });
    return { feels, color, view, solids: new Solids(view), watch: new Stopwatch(), numbers: readouts(cell, entries), lab: null, skin: null };
  });
  const bar = controls(root);
  const friction = bar.slider("Friction", { min: 0, max: 1, step: 0.1, value: 0.4 }, () => restart());
  const softness = bar.slider("Softness of the folds", { min: -4, max: 1, step: 0.5, value: -1, format: (v) => `${digits(10 ** v, 2)} m/N` }, () => restart());
  bar.button("Let it fall again", () => restart());
  let time = 0;
  let tested = 0;

  function restart() {
    for (const lane of lanes) {
      lane.lab?.free();
      if (lane.skin) lane.solids.free(lane.skin);
      const lab = new ClothLab(COLUMNS, ROWS, SPACING, 0.7, true);
      lab.setFloor(0.5 * lab.thickness);
      lab.setSteps(SUBSTEPS, 1);
      lab.setBending(10 ** softness.value);
      lab.setSurface(lane.feels, friction.value);
      lane.lab = lab;
      lane.skin = new ClothSkin(lab.triangles(), lab.positions());
      lane.watch.value = 0;
      lane.view.dirty = true;
    }
    time = 0;
    tested = 0;
  }

  function draw({ view, solids, skin, color }) {
    view.clear();
    view.floor(0.5, 0.125);
    solids.draw([{ mesh: skin, color: colors[color], core: mix(colors[color], colors.stage, 0.45) }], { shadows: true });
    view.flush();
  }

  restart();
  return {
    redraw: () => lanes.forEach((lane) => (lane.view.dirty = true)),
    frame() {
      const moves = time < DURATION;
      time += FRAME;
      for (const lane of lanes) {
        if (moves) {
          lane.watch.run(() => lane.lab.step(FRAME));
          lane.skin.move(lane.lab.positions());
          lane.numbers.set({ crossed: whole(lane.lab.crossedPairs()), time: `${digits(lane.watch.value, 2)} ms` });
          if (lane.feels) {
            tested += 0.1 * (lane.lab.testedPairs() - tested);
            const count = COLUMNS * ROWS;
            lane.numbers.set({ tested: whole(tested), all: whole((SUBSTEPS * count * (count - 1)) / 2) });
          }
        }
        if (moves || lane.view.dirty) draw(lane);
        lane.view.dirty = false;
      }
    },
  };
}
