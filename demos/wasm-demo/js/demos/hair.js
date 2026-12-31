// A head with thousands of hairs. A few hundred are simulated, and the others follow them.

import { View, colors, draggable } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { WorldScene, clock, weld } from "../world-scene.js";
import { HairLines } from "../hair-lines.js";
import { iconButton } from "../icons.js";
import { axisAngle, clamp } from "../math.js";

const DT = 1 / 60;
const [GUIDES, DRAWN, PIECES] = [320, 3600, 14];
/** How far the hand can move the head, in m. */
const REACH = 0.14;
/** Length, reach, radius and height of the curls in m, locks, and points drawn for each piece. */
const STYLES = {
  straight: { name: "Straight", numbers: [0.3, 0.05, 0, 0.1, 0.25], finer: 2, color: "#7a4a2b" },
  wavy: { name: "Wavy", numbers: [0.32, 0.045, 0.009, 0.085, 0.5], finer: 3, color: "#8a6440" },
  curly: { name: "Curly", numbers: [0.25, 0.05, 0.0085, 0.032, 0.7], finer: 5, color: "#5b3524" },
  short: { name: "Short", numbers: [0.045, 0.07, 0, 0.1, 0], finer: 1, color: "#3c3431" },
};
const TEXT = {
  straight: "Each hair is a chain of points that does not want to bend. Drag the head and let go.",
  wavy: "The simulation only knows the middle of each wave. The wave is wound around it for the picture.",
  curly: "Curls work like waves, only tighter. They fill more space, so the hair looks thicker.",
  short: "Short hair is stiff enough to stand up by itself. Its weight only grows with its length, but the force that bends it grows much faster.",
};

export function mount(root, { WorldLab, HairLab }) {
  const style = choice(root, "Style", Object.entries(STYLES).map(([id, { name }]) => [id, name]), "straight", () => dress());
  const canvas = stage(root, "The head of a mannequin with thousands of hairs. Drag the head to move it, or drag beside it to look around.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { few: "Simulated hairs", many: "Drawn hairs", points: "Points", time: "Computing time for a picture" });
  const bar = controls(root);
  const wind = bar.slider("Wind", { min: 0, max: 8, step: 0.5, value: 0, format: (v) => `${v} m/s` }, () => air());
  const share = bar.slider("Shared speed", { min: 0, max: 60, step: 5, value: 15, format: (v) => `${v} %` }, () => air());
  const few = bar.toggle("Simulated hairs only", false, () => (dirty = true));
  iconButton(bar, "shake", "Shake the head", () => (shake = 1.6));
  const view = new View(canvas, { target: [0, -0.105, 0], fit: [0.32, 0.235], yaw: -0.55, pitch: 0.16 });
  const scene = new WorldScene(view, { low: [-0.5, -0.352, -0.5], high: [0.5, 0.25, 0.5], tiles: 10, soft: 0.25 });
  scene.load(new WorldLab());
  const lab = HairLab.person(GUIDES, DRAWN, PIECES);
  const skins = [0, 1].map((i) => weld(lab.skin(i)));
  const [all, guides] = [new HairLines(scene), new HairLines(scene, 1)];
  const watch = new Stopwatch();
  const due = clock(DT);
  let [at, speed, goal] = [[0, 0, 0], [0, 0, 0], [0, 0, 0]];
  let held = false;
  let shake = 0;
  let time = 0;
  let dirty = true;
  draggable(view, () => [{
    at,
    reach: 0.1 * view.scale,
    move: (p) => {
      held = true;
      goal = [0, 1, 2].map((k) => clamp(p[k], -REACH, REACH));
      goal[1] = Math.max(goal[1], -0.02);
    },
  }]);
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (held = false));

  function air() {
    lab.setAir(-0.8 * wind.value, -0.6 * wind.value, share.value / 100, style.value === "short" ? 0 : 0.03);
    dirty = true;
  }

  function dress() {
    lab.setStyle(STYLES[style.value].numbers);
    lab.comb();
    air();
    for (let i = 0; i < 50; i++) lab.step(at, [], DT);
    say(TEXT[style.value]);
  }

  function step() {
    if (!held) goal = [0, 0, 0];
    // A spring with a damper leads the head to the hand.
    for (let k = 0; k < 3; k++) {
      speed[k] += DT * (160 * (goal[k] - at[k]) - 22 * speed[k]);
      at[k] += DT * speed[k];
    }
    shake = Math.max(0, shake - DT);
    time += DT;
    const nod = 0.75 * Math.min(1, 2 * shake) * Math.sin(11 * shake);
    const gust = wind.value ? 0.35 * Math.sin(2.1 * time) + 0.25 * Math.sin(5.3 * time) : 0;
    if (wind.value) lab.setAir(-0.8 * wind.value * (1 + gust), -0.6 * wind.value * (1 - gust), share.value / 100, style.value === "short" ? 0 : 0.03);
    lab.step(at, axisAngle([0, 1, 0], nod), DT);
    dirty = true;
  }

  function draw() {
    const { finer, color } = STYLES[style.value];
    const lines = [];
    watch.run(() => {
      if (few.checked) guides.set(lab.points(), PIECES + 1, colors.s2);
      else all.set(lab.drawn(finer), PIECES * finer + 1, color);
    });
    lines.push(few.checked ? guides : all);
    view.clear();
    scene.render({
      extra: skins.map((mesh, i) => {
        const pose = lab.pose(i);
        return { mesh, at: [...pose.subarray(0, 3)], turn: [...pose.subarray(3)], color: colors.shape };
      }),
      lines,
    });
    view.flush();
    numbers.set({
      few: String(lab.strands()), many: String(few.checked ? 0 : all.count), points: String((few.checked ? guides : all).flat.length / 3),
      time: `${digits(steps.value + watch.value, 2)} ms`,
    });
  }

  const steps = new Stopwatch();
  dress();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      const count = due(dt);
      if (count) steps.run(() => { for (let i = 0; i < count; i++) step(); });
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
