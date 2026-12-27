// 3D viscous fluids on a tiltable floor: toothpaste, honey, water, and mud slide.

import { drawCloud, drawGlassBox } from "../particles-3d.js";
import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";

const [NX, NY, NZ, CELL] = [20, 12, 12, 0.05];
const [W, H, D] = [NX * CELL, NY * CELL, NZ * CELL];
const FRAME = 1 / 60;

const PRESETS = {
  paste: { name: "Toothpaste", mat: "paste", viscosity: 35, yieldStress: 900, tilt: 0, text: "High yield stress keeps the ribbon tall until you tilt the floor steep enough for gravity to beat the limit." },
  honey: { name: "Honey", mat: "water", viscosity: 90, yieldStress: 0, tilt: 12, text: "Thick Newtonian liquid has zero yield stress: even a gentle tilt makes it creep smoothly downhill." },
  water: { name: "Water", mat: "water", viscosity: 0.5, yieldStress: 0, tilt: 0, text: "Low viscosity splashes across the whole tank and levels out rapidly." },
  ramp: { name: "Ramp slide", mat: "paste", viscosity: 20, yieldStress: 550, tilt: 28, text: "Tilting gravity by 28 degrees pushes the bottom layer past its yield stress so the paste slides down the floor." },
};

export function mount(root, { Mpm3Lab }) {
  const preset = choice(root, "3D fluid preset", Object.entries(PRESETS).map(([id, { name }]) => [id, name]), "paste", applyPreset);
  const canvas = stage(root, "3D viscous fluid tank with adjustable viscosity, yield stress, and floor tilt.", "tall");
  const view = new View(canvas, { target: [W / 2, H * 0.36, D / 2], fit: [W * 0.72, H * 0.78], yaw: 0.55, pitch: 0.36 });
  const say = caption(root);
  const out = readouts(root, {
    count: "Particles",
    height: "Highest point",
    speed: "Average speed",
    time: "Computing time",
  });

  const bar = controls(root);
  const viscCtrl = bar.slider("Viscosity", { min: 0.5, max: 150, step: 0.5, value: 35, format: (v) => `${digits(v, 1)} Pa·s` }, applyParams);
  const yieldCtrl = bar.slider("Yield stress", { min: 0, max: 1500, step: 50, value: 900, format: (v) => `${v} Pa` }, applyParams);
  const tiltCtrl = bar.slider("Ramp tilt", { min: 0, max: 35, step: 1, value: 0, format: (v) => `${v} deg` }, applyParams);
  bar.button("Pour more", () => {
    try {
      lab.addBlock(0, new Float32Array([0.16, 0.38, 0.16, 0.36, 0.54, 0.44]));
    } catch {
      // At particle cap.
    }
  });
  bar.button("Start again", restart);

  const watch = new Stopwatch();
  let lab = null;

  function currentMat() {
    return yieldCtrl.value > 0 ? "paste" : "water";
  }

  function applyParams() {
    if (!lab) return;
    const matName = currentMat();
    lab.setMaterial(0, matName, 1.0, yieldCtrl.value, viscCtrl.value);
    const rad = (tiltCtrl.value * Math.PI) / 180;
    lab.setWorld(9.81 * Math.sin(rad), -9.81 * Math.cos(rad), 0, 0.8, true);
  }

  function applyPreset() {
    const p = PRESETS[preset.value];
    viscCtrl.value = p.viscosity;
    yieldCtrl.value = p.yieldStress;
    tiltCtrl.value = p.tilt;
    restart();
  }

  function restart() {
    const p = PRESETS[preset.value];
    lab?.free();
    lab = new Mpm3Lab(NX, NY, NZ, CELL);
    lab.addMaterial(currentMat(), 1.0, yieldCtrl.value, viscCtrl.value);
    applyParams();
    lab.addBlock(0, new Float32Array([0.12, 0.04, 0.14, 0.38, 0.42, 0.46]));
    say(p.text);
    watch.value = 0;
  }

  function draw() {
    const places = lab.places();
    const isPaste = yieldCtrl.value > 0;
    const baseCol = isPaste ? colors.low : viscCtrl.value > 20 ? colors.s2 : colors.s1;
    const darkCol = mix(baseCol, colors.ink, 0.25);

    view.clear();
    drawGlassBox(view, [W, H, D], "back");
    drawCloud(view, places, CELL * 0.4, (i) => ((i & 3) === 0 ? darkCol : baseCol));
    drawGlassBox(view, [W, H, D], "front");
    view.flush();

    // Draw subtle gravity arrow showing ramp tilt angle.
    const rad = (tiltCtrl.value * Math.PI) / 180;
    if (tiltCtrl.value > 0) {
      view.arrow([W * 0.78, H * 0.78, D * 0.5], [0.16 * Math.sin(rad), -0.16 * Math.cos(rad), 0], colors.s2, 2.2);
    }
    view.flush();
  }

  applyPreset();
  return {
    redraw: draw,
    frame() {
      watch.run(() => lab.advance(FRAME));
      draw();
      const places = lab.places();
      const speeds = lab.speeds();
      const n = Math.max(1, places.length / 3);
      let top = 0;
      let spdSum = 0;
      for (let i = 0; i < places.length; i += 3) {
        if (places[i + 1] > top) top = places[i + 1];
        spdSum += Math.hypot(speeds[i], speeds[i + 1], speeds[i + 2]);
      }
      out.set({
        count: lab.count.toLocaleString("en-US"),
        height: `${Math.round(100 * top)} cm`,
        speed: `${digits(spdSum / n, 2)} m/s`,
        time: `${digits(watch.value, 2)} ms`,
      });
      view.dirty = false;
    },
  };
}
