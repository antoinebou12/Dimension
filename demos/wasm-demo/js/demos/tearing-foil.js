// Cloth and foil fall over the same ball. When the ball is gone, only one of them remembers it.

import { View, colors, mix } from "../view.js";
import { Stopwatch, controls, digits, h, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin, sphere } from "../cloth-skin.js";

const [SIZE, SPACING] = [33, 0.02];
const FRAME = 1 / 60;
const SUBSTEPS = 14;
const BALL = [0, 0.15, 0, 0.16];
/** Seconds until the ball goes away, and until the sheets lie still. */
const [REMOVED, DURATION] = [1.8, 5];

export function mount(root, { TearLab }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = [[false, "Cloth", "s1"], [true, "Foil", "s2"]].map(([yields, name, color]) => {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    pair.append(cell);
    const view = new View(stage(cell, `${name} that fell over a ball. Drag to turn the view.`), { target: [0, 0.13, 0], fit: [0.46, 0.32], yaw: 0.6, pitch: 0.3 });
    const entries = { height: "Height of the middle", time: "Computing time for a picture" };
    return { yields, color, view, solids: new Solids(view), watch: new Stopwatch(), numbers: readouts(cell, entries), lab: null, skin: null };
  });
  const bar = controls(root);
  const stretch = bar.slider("The foil yields at a stretch of", { min: 1, max: 20, value: 2, format: (v) => `${v} %` }, () => restart());
  const fold = bar.slider("A fold stays from an angle of", { min: 20, max: 180, step: 5, value: 40, format: (v) => (v === 180 ? "never" : `${v}°`) }, () => restart());
  bar.button("Again", () => restart());
  const ball = sphere(BALL[3] - 0.006);
  const middle = (SIZE * SIZE - 1) / 2;
  let time = 0;

  function restart() {
    for (const lane of lanes) {
      lane.lab?.free();
      if (lane.skin) lane.solids.free(lane.skin);
      const lab = new TearLab(SIZE, SIZE, SPACING, 0.34, false);
      lab.setFloor(0);
      lab.setCloth(1e-2, 0.4, SUBSTEPS);
      if (lane.yields) lab.setMaterial(1e-4, stretch.value / 100, 0, 2, fold.value);
      else lab.setMaterial(1e-4, Infinity, 0, 2, 180);
      lab.setBall(...BALL);
      lane.lab = lab;
      lane.skin = new ClothSkin(lab.triangles(), lab.positions());
      lane.watch.value = 0;
      lane.view.dirty = true;
    }
    time = 0;
  }

  function draw({ view, solids, skin, color }) {
    view.clear();
    view.floor(0.5, 0.125);
    const items = [{ mesh: skin, color: colors[color], core: mix(colors[color], colors.stage, 0.45) }];
    if (time < REMOVED) items.push({ mesh: ball, place: BALL.slice(0, 3), color: colors.shape });
    solids.draw(items, { shadows: true });
    view.flush();
    view.dirty = false;
  }

  restart();
  return {
    redraw: () => lanes.forEach(draw),
    frame() {
      if (time < DURATION) {
        const before = time;
        time += FRAME;
        for (const lane of lanes) {
          if (before < REMOVED && time >= REMOVED) lane.lab.setBall(0, 0, 0, 0);
          lane.watch.run(() => lane.lab.step(FRAME));
          const positions = lane.lab.positions();
          lane.skin.move(positions);
          lane.numbers.set({ height: `${digits(100 * positions[3 * middle + 1], 3)} cm`, time: `${digits(lane.watch.value, 2)} ms` });
          lane.view.dirty = true;
        }
      }
      lanes.filter((lane) => lane.view.dirty).forEach(draw);
    },
  };
}
