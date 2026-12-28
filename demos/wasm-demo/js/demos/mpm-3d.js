// Interactive 3D MLS-MPM box with jelly, snow, sand, and toothpaste.

import { INKS } from "../materials.js";
import { drawCloud, drawGlassBox } from "../particles-3d.js";
import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const [NX, NY, NZ, CELL] = [18, 14, 18, 0.05];
const [W, H, D] = [NX * CELL, NY * CELL, NZ * CELL];
const FRAME = 1 / 60;
const NAMES = ["jelly", "snow", "sand", "paste", "water"];
const LIMITS = { jelly: 0, snow: 10, sand: 35, paste: 500, water: 0 };
const VISCOSITY = { jelly: 0, snow: 0, sand: 0, paste: 25, water: 0.001 };

const SCENES = {
  four: {
    name: "Four blocks",
    text: "Four 3D blocks fall onto the floor together. Jelly bounces back, snow compacts permanently, sand spreads into a cone, and toothpaste slumps slightly and stops.",
    build(lab) {
      lab.addBlock(0, new Float32Array([0.12, 0.16, 0.14, 0.32, 0.36, 0.34]));
      lab.addBlock(1, new Float32Array([0.52, 0.16, 0.14, 0.72, 0.36, 0.34]));
      lab.addBlock(2, new Float32Array([0.12, 0.16, 0.52, 0.32, 0.36, 0.72]));
      lab.addBlock(3, new Float32Array([0.52, 0.16, 0.52, 0.72, 0.36, 0.72]));
    },
  },
  snowball: {
    name: "Snowball",
    text: "A 3D snowball flies into a rigid sphere. The front compresses and hardens; the sides stretch past the tensile limit and fracture apart.",
    build(lab) {
      lab.addBall(1, new Float32Array([0.22, 0.36, 0.45, 0.14, 3.2, 0.2, 0]));
      lab.setSpheres(new Float32Array([0.6, 0.3, 0.45, 0.12, 0, 0, 0]));
    },
    post: [0.6, 0.3, 0.45, 0.12],
  },
  sand: {
    name: "Sand tower",
    text: "A tall column of 3D sand collapses under gravity and Drucker-Prager friction until its sides match the angle of repose.",
    build(lab) {
      lab.addBlock(2, new Float32Array([0.32, 0.04, 0.32, 0.58, 0.5, 0.58]));
    },
  },
  paste: {
    name: "Toothpaste",
    text: "A block of yield-stress paste drops and bends without flattening out, while a splash of water runs straight off to the walls.",
    build(lab) {
      lab.addBlock(3, new Float32Array([0.18, 0.18, 0.32, 0.38, 0.48, 0.56]));
      lab.addBlock(4, new Float32Array([0.54, 0.12, 0.3, 0.74, 0.4, 0.58]));
    },
  },
};

export function mount(root, { Mpm3Lab }) {
  const scene = choice(root, "3D scene", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "four", restart);
  const canvas = stage(root, "Interactive 3D MLS-MPM simulation tank. Drag to orbit.", "tall");
  const view = new View(canvas, { target: [W / 2, H * 0.4, D / 2], fit: [W * 0.72, H * 0.78], yaw: 0.65, pitch: 0.38 });
  legend(root, NAMES.map((name) => [INKS[name], name[0].toUpperCase() + name.slice(1)]));
  const say = caption(root);
  const out = readouts(root, { count: "Particles", steps: "Substeps", time: "Computing time" });

  const bar = controls(root);
  const stiff = bar.slider("Stiffness", { min: -2, max: 1, step: 0.5, value: 0, format: (v) => `x ${digits(2 ** v, 2)}` }, applySettings);
  const angle = bar.slider("Sand angle", { min: 10, max: 50, step: 1, value: 35, format: (v) => `${v} deg` }, applySettings);
  const cutaway = bar.toggle("Look inside", false, () => { dirty = true; });
  bar.button("Start again", restart);

  const watch = new Stopwatch();
  let lab = null;
  let dirty = true;

  function applySettings() {
    if (!lab) return;
    NAMES.forEach((name, i) => {
      lab.setMaterial(i, name, 2 ** stiff.value, name === "sand" ? angle.value : LIMITS[name], VISCOSITY[name]);
    });
  }

  function restart() {
    lab?.free();
    lab = new Mpm3Lab(NX, NY, NZ, CELL);
    NAMES.forEach((name) => lab.addMaterial(name, 1, LIMITS[name], VISCOSITY[name]));
    lab.setWorld(0, -9.81, 0, 0.55, false);
    applySettings();
    SCENES[scene.value].build(lab);
    watch.value = 0;
    say(SCENES[scene.value].text);
    dirty = true;
  }

  function draw() {
    const places = lab.places();
    const kinds = lab.kinds();
    const cut = cutaway.checked;
    const palette = NAMES.map((n) => colors[INKS[n]]);
    const shaded = palette.map((c) => mix(c, colors.ink, 0.25));

    view.clear();
    drawGlassBox(view, [W, H, D], "back");
    const post = SCENES[scene.value].post;
    if (post) {
      view.ball([post[0], post[1], post[2]], post[3], mix(colors.shape, colors.ink, 0.35));
    }
    drawCloud(view, places, CELL * 0.38, (i, depth) => {
      if (cut && depth > 0.04) return null;
      const k = kinds[i];
      return (i & 3) === 0 ? shaded[k] : palette[k];
    });
    drawGlassBox(view, [W, H, D], "front");
    view.flush();
    dirty = false;
  }

  restart();
  return {
    redraw: draw,
    frame() {
      let steps = 0;
      watch.run(() => {
        steps = lab.advance(FRAME);
      });
      draw();
      out.set({
        count: lab.count.toLocaleString("en-US"),
        steps: String(steps),
        time: `${digits(watch.value, 2)} ms`,
      });
      dirty = false;
      view.dirty = false;
    },
  };
}
