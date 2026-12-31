// A balloon on the floor. The pointer pulls its skin, and a plate presses it from above.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, readouts, stage } from "../ui.js";
import { Solids, solid } from "../solids.js";
import { ClothSkin } from "../cloth-skin.js";
import { iconButton } from "../icons.js";

const DT = 1 / 60;
const RADIUS = 0.05;
const UP = 0.3;
const HALF = [0.13, 0.006, 0.13];

function slab() {
  const points = Array.from({ length: 8 }, (_, i) => HALF.map((h, k) => ((i >> k) & 1 ? h : -h)));
  const sides = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
  return solid(points, sides.flatMap(([a, b, c, d]) => [a, b, c, a, c, d]));
}

export function mount(root, { BalloonLab }) {
  const canvas = stage(root, "A balloon in 3D between the floor and a plate. Pull its skin with the pointer, or drag beside it to turn the view.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { size: "Radius", volume: "Volume", pressure: "More pressure than outside", force: "Force on the plate", product: "Pressure × area there" });
  const bar = controls(root);
  const gas = bar.slider("Air inside", { min: 0.6, max: 6, step: 0.1, value: 3.5, format: (v) => `${v.toFixed(1)} l` });
  const press = bar.slider("Height of the plate", { min: 8, max: 100 * UP, step: 0.5, value: 100 * UP, format: (v) => `${v} cm` });
  const arrows = bar.toggle("Pressure", true, () => (dirty = true));
  iconButton(bar, "again", "Drop the balloon again", () => restart());
  const view = new View(canvas, { target: [0, 0.135, 0], fit: [0.3, 0.19], yaw: 0.5, pitch: 0.2 });
  const solids = new Solids(view);
  const plate = slab();
  const watch = new Stopwatch();
  let [lab, skin, positions] = [null, null, null];
  let [air, height] = [0, UP];
  let mean = [0, 0, 0, 0];
  let held = null;
  let dirty = true;

  function restart() {
    lab?.free();
    if (skin) solids.free(skin);
    lab = new BalloonLab(RADIUS, 0.16);
    [height, held] = [UP, null];
    press.value = 100 * UP;
    positions = lab.positions();
    skin = new ClothSkin(lab.triangles(), positions, { half: 0 });
    mean = [...lab.measure()];
    air = mean[0];
  }

  draggable(view, () => {
    const out = [];
    const { normals } = skin;
    for (let i = 0; i < positions.length; i += 3) {
      const at = [positions[i], positions[i + 1], positions[i + 2]];
      // Only the side toward the eye.
      if (view.toView([at[0] + normals[i], at[1] + normals[i + 1], at[2] + normals[i + 2]])[2] < view.toView(at)[2]) continue;
      out.push({
        at,
        reach: 18,
        move: (place) => {
          if (held == null) lab.grab(i / 3, 0.02);
          held = i;
          lab.moveHand(place[0], Math.max(place[1], 0.01), place[2]);
        },
      });
    }
    return out;
  });
  const letGo = () => {
    if (held != null) lab.release();
    held = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function step() {
    const toward = (from, to, most) => from + Math.min(most, Math.max(-most, to - from));
    air = toward(air, gas.value, 0.05 * air);
    height = toward(height, press.value / 100, 0.004);
    lab.setGas(air);
    lab.setPlate(height < UP ? height : undefined);
    lab.step(DT);
    lab.measure().forEach((v, i) => (mean[i] += 0.2 * (v - mean[i])));
    positions = lab.positions();
    skin.move(positions);
  }

  function draw() {
    view.clear();
    view.floor(0.4, 0.1);
    const color = colors.s2;
    const thin = Math.min(0.5, 0.1 * mean[0]);
    const pale = mix(color, "#ffffff", thin);
    solids.draw([{ mesh: skin, color: pale, core: pale }, { mesh: plate, place: [0, height + HALF[1], 0], color: colors.shape }], { shadows: true });
    if (arrows.checked) {
      const { normals } = skin;
      for (let i = 0; i < positions.length; i += 21) {
        const at = [positions[i], positions[i + 1], positions[i + 2]];
        const push = [0, 1, 2].map((k) => 0.012 * mean[1] * normals[i + k]);
        const [, , near] = view.toView(at);
        if (view.toView([at[0] + push[0], at[1] + push[1], at[2] + push[2]])[2] > near) view.arrow(at, push, colors.ink, 1.3, 5);
      }
    }
    if (held != null) view.dot([positions[held], positions[held + 1], positions[held + 2]], 6, colors.s1, { lift: 50 });
    view.flush();
    const [volume, pressure, force, area] = mean;
    const radius = Math.cbrt((0.75e-3 * volume) / Math.PI);
    numbers.set({
      size: `${(radius / RADIUS).toFixed(2)} × at rest`, volume: `${volume.toFixed(2)} l`, pressure: `${pressure.toFixed(2)} kPa`,
      force: `${force.toFixed(1)} N`, product: `${(0.1 * pressure * area).toFixed(1)} N`,
    });
    say(area > 3
      ? "The plate feels the pressure times the area that it touches. More weight needs more area, so the balloon gets flatter. This is how a tire carries a car."
      : radius / RADIUS < 1.35
        ? "The skin is still thick. Blowing the balloon up gets harder until it has about 1.4 times its size."
        : "More air, but less pressure! The skin gets thinner while it grows, and a large ball needs less pressure for the same pull in its skin.");
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      watch.run(step);
      draw();
      dirty = view.dirty = false;
    },
  };
}
