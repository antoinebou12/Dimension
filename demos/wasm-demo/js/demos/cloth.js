// A sheet that falls over a ball, or a flag in the wind. The pointer can pull it.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin, sphere } from "../cloth-skin.js";

const SPACING = 0.03;
const FRAME = 1 / 60;
const BALL = [0, 0.42, 0, 0.3];
const SCENES = {
  ball: { size: [40, 40], height: 0.95, upright: false, target: [0, 0.45, 0], fit: [0.95, 0.62], yaw: 0.6, pitch: 0.35 },
  flag: { size: [40, 27], height: 0.95, upright: true, target: [0.15, 0.72, 0.1], fit: [0.95, 0.72], yaw: 0.45, pitch: 0.18 },
};

export function mount(root, { ClothLab }) {
  const scene = choice(root, "Scene", [["ball", "Sheet over a ball"], ["flag", "Flag in the wind"]], "ball", () => restart());
  const canvas = stage(root, "Cloth in 3D. Pull it with the pointer, or drag beside it to turn the view.", "tall");
  const say = caption(root);
  const bar = controls(root);
  const mode = bar.select("How to spend the work", [["steps", "Many small steps"], ["rounds", "Many rounds in one step"]], "steps", () => settings());
  const work = bar.slider("Rounds in each picture", { min: 1, max: 30, value: 10 }, () => settings());
  const softness = bar.slider("Softness of the folds", { min: -4, max: 1, step: 0.5, value: -1, format: (v) => `${digits(10 ** v, 2)} m/N` }, () => settings());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { particles: "Particles", links: "Links", stretch: "Average stretch", time: "Computing time for a picture" });
  const view = new View(canvas, SCENES.ball);
  const solids = new Solids(view);
  const ball = sphere(BALL[3]);
  const watch = new Stopwatch();
  let lab = null;
  let skin = null;
  let positions = null;
  let held = null;
  let time = 0;
  let stretch = 0;

  function settings() {
    const many = mode.value === "steps";
    lab.setSteps(many ? work.value : 1, many ? 1 : work.value);
    lab.setBending(10 ** softness.value);
    say(many
      ? "Each picture has many small steps, with one round of corrections in each. The cloth hardly gets longer. Now spend the same work on many rounds in one step, and look at the stretch."
      : "Each picture has one large step with many rounds of corrections. It costs almost the same, but the cloth stretches several times as much.");
  }

  function restart() {
    lab?.free();
    if (skin) solids.free(skin);
    const { size, height, upright, target, fit, yaw, pitch } = SCENES[scene.value];
    lab = new ClothLab(...size, SPACING, height, upright);
    lab.setFloor(0.004);
    if (upright) {
      // The pole is on the left side.
      for (let row = 0; row < size[1]; row++) lab.pin(row * size[0]);
    } else {
      lab.setBall(BALL[0], BALL[1], BALL[2], BALL[3] + 0.008);
    }
    Object.assign(view, { target, fit, yaw, pitch });
    view.resize();
    positions = lab.positions();
    skin = new ClothSkin(lab.triangles(), positions);
    held = null;
    time = 0;
    stretch = 0;
    watch.value = 0;
    const [edges, folds] = lab.links();
    numbers.set({ particles: size[0] * size[1], links: edges + folds });
    settings();
  }

  draggable(view, () =>
    Array.from({ length: positions.length / 3 }, (_, i) => ({
      at: [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]],
      reach: 25,
      move: (place) => {
        held = i;
        lab.grab(i, place[0], Math.max(place[1], 0.02), place[2]);
      },
    })));
  const letGo = () => {
    if (held != null) lab.release();
    held = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    view.clear();
    view.floor(1, 0.25);
    const items = [{ mesh: skin, color: colors.s1, core: mix(colors.s1, colors.stage, 0.45) }];
    if (scene.value === "ball") items.push({ mesh: ball, place: BALL.slice(0, 3), color: colors.shape });
    solids.draw(items, { shadows: true });
    if (scene.value === "flag") {
      const top = [positions[0], positions[1] + 0.04, 0];
      view.capsule([top[0], 0, 0], top, 0.012, colors.shape);
    }
    if (held != null) view.dot([positions[3 * held], positions[3 * held + 1], positions[3 * held + 2]], 6, colors.s2, { lift: 50 });
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      time += FRAME;
      if (scene.value === "flag") {
        // The wind changes its direction a little, or the flag would find a place and stay there.
        lab.setWind(10 + 2 * Math.sin(0.9 * time), 0, 3 * Math.sin(1.7 * time));
      }
      watch.run(() => lab.step(FRAME));
      positions = lab.positions();
      skin.move(positions);
      stretch += 0.1 * (lab.averageStretch() - stretch);
      numbers.set({ stretch: `${digits(100 * stretch, 2)} %`, time: `${digits(watch.value, 2)} ms` });
      draw();
      view.dirty = false;
    },
  };
}
