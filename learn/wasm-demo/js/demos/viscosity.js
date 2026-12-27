// The same block falls over in three boxes: water, a thick liquid, and paste with a limit.

import { drawParticles, drawWalls, squares } from "../materials.js";
import { View } from "../view.js";
import { Stopwatch, controls, digits, h, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, CELL] = [26, 20, 0.04];
const [WIDTH, HEIGHT] = [COLUMNS * CELL, ROWS * CELL];
const FRAME = 1 / 60;

export function mount(root, { MpmLab }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const lanes = [["water", "Water", "s1"], ["thick", "A thick liquid", "s1"], ["paste", "Paste with a limit", "low"]].map(([id, name, color]) => {
    const cell = h("div", { "data-lane": id }, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    row.append(cell);
    const canvas = stage(cell, `${name} in a box. The block falls over.`);
    canvas.style.aspectRatio = `${WIDTH + 0.05} / ${HEIGHT + 0.03}`;
    canvas.style.height = "auto";
    const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2 - 0.01, 0], fit: [WIDTH / 2 + 0.025, HEIGHT / 2 + 0.015] });
    const numbers = readouts(cell, { [`${id}-height`]: "Highest place", [`${id}-speed`]: "Average speed" });
    return { id, view, numbers, material: id === "paste" ? "paste" : "water", lab: null, shade: null };
  });
  const bar = controls(root);
  const thick = bar.slider("Viscosity of the thick liquid", { min: -1, max: 2.25, step: 0.25, value: 1.5, format: (v) => `${digits(10 ** v, 2)} Pa·s` }, () => settings());
  const limit = bar.slider("Limit of the paste", { min: 0, max: 2000, step: 100, value: 600, format: (v) => `${v} Pa` }, () => settings());
  bar.button("Start again", () => restart());
  const total = readouts(root, { "lanes-time": "Computing time for a picture of all three" });
  const watch = new Stopwatch();

  function settings() {
    for (const { id, lab, material } of lanes) {
      const viscosity = { water: 0.001, thick: 10 ** thick.value, paste: 10 }[id];
      lab.setMaterial(0, material, 1, id === "paste" ? limit.value : 0, viscosity);
    }
  }

  function restart() {
    for (const lane of lanes) {
      lane.lab?.free();
      lane.lab = new MpmLab(COLUMNS, ROWS, CELL);
      lane.lab.addMaterial(lane.material, 1, 0, 0.001);
      lane.lab.setWorld(0, -9.81, 0, true);
      lane.lab.addBlock(0, 0, 0, 0.36, 0.6);
      lane.shade = squares(lane.lab.places(), 0.12);
    }
    settings();
  }

  function draw({ id, view, lab, shade, material, numbers }) {
    view.clear();
    drawWalls(view, WIDTH, HEIGHT);
    drawParticles(view, lab, [material], shade, 0.55 * CELL);
    view.flush();
    const [places, speeds] = [lab.places(), lab.speeds()];
    let [top, sum] = [0, 0];
    for (let i = 0; i < places.length; i += 2) {
      top = Math.max(top, places[i + 1]);
      sum += Math.hypot(speeds[i], speeds[i + 1]);
    }
    numbers.set({ [`${id}-height`]: `${Math.round(100 * top)} cm`, [`${id}-speed`]: `${(sum / (places.length / 2)).toFixed(2)} m/s` });
  }

  restart();
  return {
    redraw: () => lanes.forEach(draw),
    frame() {
      watch.run(() => lanes.forEach(({ lab }) => lab.advance(FRAME)));
      for (const lane of lanes) {
        draw(lane);
        lane.view.dirty = false;
      }
      total.set({ "lanes-time": `${digits(watch.value, 2)} ms` });
    },
  };
}
