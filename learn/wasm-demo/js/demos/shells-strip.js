// A flat strip and a folded one hang from a wall. The fold makes it many times stiffer.

import { View, colors, mix } from "../view.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";
import { boxShape } from "../shapes.js";

const FRAME = 1 / 60;
const [LONG, WIDE, COLUMNS, ROWS] = [0.1, 0.03, 14, 4];
const [YOUNG, POISSON, DENSITY] = [2e6, 0.45, 1100];
/** The strip is held up to here. */
const CLAMP = LONG / COLUMNS;

export function mount(root, { ShellLab }) {
  const canvas = stage(root, "Two rubber strips that stick out of a wall. The flat one hangs down, and the folded one almost not.");
  const view = new View(canvas, { target: [0.045, -0.02, 0], fit: [0.085, 0.055], yaw: 0.6, pitch: 0.25 });
  const solids = new Solids(view);
  legend(root, [["s1", "Flat"], ["s2", "Folded along the middle"]]);
  const bar = controls(root);
  const thickness = bar.slider("Thickness", { min: 1, max: 6, step: 0.5, value: 3, format: (v) => `${v} mm` }, () => restart());
  const fold = bar.slider("Height of the fold", { min: 0, max: 12, step: 1, value: 6, format: (v) => `${v} mm` }, () => restart());
  const numbers = readouts(root, { flat: "Flat strip hangs down", formula: "Formula for a small bend", folded: "Folded strip hangs down" });
  const say = caption(root);
  const wall = boxShape([0.004, 0.03, 0.055]);
  let strips = [];

  function restart() {
    for (const { lab, skin } of strips) {
      solids.free(skin);
      lab.free();
    }
    const material = [YOUNG, POISSON, DENSITY, thickness.value / 1000, Infinity, 0];
    strips = [[0, -0.026, "s1"], [fold.value / 1000, 0.026, "s2"]].map(([high, z, color]) => {
      const lab = ShellLab.strip(LONG, WIDE, high, COLUMNS, ROWS, material);
      lab.setWorld(9.81, 8, undefined);
      lab.holdLeft(1.01 * CLAMP);
      const positions = lab.positions();
      return { lab, z, color, start: end(positions), skin: new ClothSkin(lab.triangles(), positions, { half: thickness.value / 2000, rim: true }) };
    });
    const free = LONG - 0.5 * CLAMP;
    const load = 9.81 * DENSITY * (thickness.value / 1000);
    numbers.set({ formula: `${digits((1000 * load * free ** 4) / (8 * strips[0].lab.bendingStiffness()), 3)} mm` });
    say(`The weight grows with the thickness, but the stiffness with its third power. So a strip that is twice as thick hangs down only a quarter as far.${fold.value ? " A fold helps even more: to bend a roof, one has to stretch it, and that is hard." : ""}`);
  }

  /** The height of the free end, as the mean over its width. */
  function end(positions) {
    let sum = 0;
    for (let k = 0; k <= ROWS; k++) sum += positions[positions.length - 2 - 3 * k];
    return sum / (ROWS + 1);
  }

  function draw() {
    view.clear();
    solids.draw([
      { mesh: wall, place: [-0.004 + CLAMP * 0.5, 0, 0], color: colors.shape },
      ...strips.map(({ skin, z, color }) => ({ mesh: skin, place: [0, 0, z], color: colors[color], core: mix(colors[color], colors.stage, 0.35) })),
    ]);
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      const sags = strips.map(({ lab, skin, start }) => {
        lab.step(FRAME);
        const positions = lab.positions();
        skin.move(positions);
        return `${digits(1000 * Math.max(0, start - end(positions)), 3)} mm`;
      });
      numbers.set({ flat: sags[0], folded: sags[1] });
      draw();
    },
  };
}
