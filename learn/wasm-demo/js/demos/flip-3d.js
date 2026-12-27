// Interactive 3D FLIP/PIC water tank with speed-colored droplets.

import { drawCloud, drawGlassBox } from "../particles-3d.js";
import { View, colors, mix } from "../view.js";
import { Stopwatch, controls, digits, legend, readouts, stage } from "../ui.js";

const [NX, NY, NZ, CELL] = [20, 14, 14, 0.05];
const [W, H, D] = [NX * CELL, NY * CELL, NZ * CELL];
const FRAME = 1 / 60;
const RAMPS = 12;

export function mount(root, { Flip3Lab }) {
  const canvas = stage(root, "3D FLIP water tank splashing from a dam break. Drag to orbit.", "tall");
  const view = new View(canvas, { target: [W / 2, H * 0.38, D / 2], fit: [W * 0.72, H * 0.8], yaw: 0.62, pitch: 0.35 });
  legend(root, [
    ["s1", "Slow water"],
    ["seq-0", "Fast spray and foam"],
  ]);

  const bar = controls(root);
  const flipCtrl = bar.slider("Share of FLIP", { min: 0, max: 1, step: 0.05, value: 0.95, format: (v) => `${Math.round(100 * v)} %` }, applyOptions);
  const roundsCtrl = bar.slider("Rounds for the pressure", { min: 4, max: 40, step: 2, value: 18 });
  const firmCtrl = bar.toggle("Push out of crowded cells", true, applyOptions);
  bar.button("Drop a splash", () => {
    lab.stir(new Float32Array([W * 0.5, H * 0.45, D * 0.5, 0.25, 0.6, 2.8, 0.4]));
  });
  bar.button("Start again", restart);

  const out = readouts(root, {
    count: "Particles",
    cells: "Wet cells",
    speed: "Average speed",
    time: "Computing time",
  });

  const watch = new Stopwatch();
  let lab = null;

  function applyOptions() {
    lab?.setOptions(flipCtrl.value, firmCtrl.checked ? 0.12 : 0.0);
  }

  function restart() {
    lab?.free();
    lab = new Flip3Lab(NX, NY, NZ, CELL);
    lab.fill(new Float32Array([CELL * 1.1, CELL * 1.1, CELL * 1.1, CELL * 7.6, CELL * 8.6, CELL * 12.6]));
    applyOptions();
    watch.value = 0;
  }

  function draw() {
    const pos = lab.positions();
    const vel = lab.velocities();
    const palette = Array.from({ length: RAMPS }, (_, i) => mix(colors.s1, "#eef6ff", (i / (RAMPS - 1)) * 0.85));

    view.clear();
    drawGlassBox(view, [W, H, D], "back");
    drawCloud(view, pos, CELL * 0.34, (i) => {
      const spd = Math.hypot(vel[3 * i], vel[3 * i + 1], vel[3 * i + 2]);
      const bin = Math.min(RAMPS - 1, Math.floor((spd / 3.2) * RAMPS));
      return palette[bin];
    });
    drawGlassBox(view, [W, H, D], "front");
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      watch.run(() => lab.step(FRAME, 2, roundsCtrl.value));
      draw();
      const ke = lab.energy()[0];
      out.set({
        count: lab.count.toLocaleString("en-US"),
        cells: lab.wetCells().toLocaleString("en-US"),
        speed: `${digits(Math.sqrt(2 * ke), 2)} m/s`,
        time: `${digits(watch.value, 2)} ms`,
      });
      view.dirty = false;
    },
  };
}
