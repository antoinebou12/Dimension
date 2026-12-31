// A person of eleven bones between an animation and the simulation.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { WorldScene, clock } from "../world-scene.js";
import { pullable } from "../joint-scene.js";
import { iconButton } from "../icons.js";
import { DOLL_LOOK } from "../doll.js";
import { sub } from "../math.js";

const DT = 1 / 60;
const FEET = [0, 0, 0];
const BALLS = 6;
const WAYS = {
  keyed: { name: "Keyed", text: "The animation moves the bones, and nothing can stop them. The balls bounce off, but the figure does not even notice. This is hard keying." },
  chased: { name: "Chased", strength: { min: 0.05, max: 1, step: 0.05, value: 0.3 }, text: "Every bone gets the speed that leads to the animation. A ball can push it away for a moment, and then it comes back. This is soft keying." },
  driven: { name: "Motors", strength: { min: 0, max: 200, step: 10, value: 90 }, text: "Only the hips are carried along. Motors in the joints turn all other bones, and each one has a largest torque. So the arms get tired when you hang on to them." },
  limp: { name: "Limp", text: "Nobody moves the bones anymore. Only the joints hold them together, with limits like in a real body: a knee bends to one side only." },
};

export function mount(root, { WorldLab }) {
  const way = choice(root, "How it follows", Object.entries(WAYS).map(([id, { name }]) => [id, name]), "chased", () => pick());
  const canvas = stage(root, "A person that moves. Pull its arms and legs with the pointer, or throw balls.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { off: "Away from the animation", hits: "Hits", sleeping: "Bodies at rest" });
  const bar = controls(root);
  const clip = bar.select("Movement", [["walk", "Walk"], ["wave", "Wave"], ["jump", "Jumping jack"], ["stand", "Stand"]], "walk", () => (dirty = true));
  const strength = {
    chased: bar.slider("Strength", { ...WAYS.chased.strength, format: (v) => `${Math.round(100 * v)} %` }),
    driven: bar.slider("Largest torque", { ...WAYS.driven.strength, format: (v) => `${v} N·m` }),
  };
  const ghost = bar.toggle("Show the animation", true, () => (dirty = true));
  iconButton(bar, "ball", "Throw a ball", () => throwBall());
  iconButton(bar, "again", "Start again", () => load());
  const view = new View(canvas, { target: [0, 0.95, 0], fit: [2, 1.12], yaw: 0.55, pitch: 0.16 });
  const scene = new WorldScene(view, { low: [-3.5, 0, -3.5], high: [3.5, 2.6, 3.5], tiles: 2, soft: 0.2 });
  const due = clock(DT);
  let doll = 0;
  let balls = [];
  let next = 0;
  let time = 0;
  let hits = 0;
  let wait = 1.5;
  let used = false;
  let dirty = true;
  pullable(view, () => scene, 500);

  function load() {
    scene.load(new WorldLab());
    scene.floor();
    doll = scene.lab.addDoll(FEET);
    scene.dress("s1", 5);
    DOLL_LOOK.forEach((color, i) => (scene.bodies[doll + i].color = color));
    balls = Array.from({ length: BALLS }, (_, i) => scene.add("ball", [0.12], [1.1 + 0.3 * (i % 3), 0.12, -1.5 + 0.3 * Math.floor(i / 3)], { mass: 4, color: "s2" }));
    [next, time, hits, wait] = [0, 0, 0, 1.5];
    pick();
  }

  function pick() {
    for (const [id, slider] of Object.entries(strength)) slider.input.closest(".control").hidden = id !== way.value;
    say(WAYS[way.value].text);
    dirty = true;
  }

  function throwBall(own = true) {
    used ||= own;
    const ball = balls[next++ % BALLS];
    const side = next % 2 ? 1 : -1;
    const from = [1.7 * side, 1.5, 1.6];
    const chest = [...scene.lab.poses().subarray(7 * (doll + 1), 7 * (doll + 1) + 3)];
    const to = sub(chest, from);
    const seconds = Math.hypot(...to) / 9;
    scene.lab.place(ball, from, []);
    scene.lab.kick(ball, [to[0] / seconds, to[1] / seconds + 0.5 * 9.81 * seconds, to[2] / seconds], [0, 0, 0]);
  }

  function step() {
    const { lab } = scene;
    const id = way.value;
    // Until someone throws, a ball comes now and then.
    wait -= DT;
    if (!used && wait < 0) {
      throwBall(false);
      wait = 2.4;
    }
    lab.moveDoll(id, clip.value, time, FEET, strength[id]?.value ?? 0, 0.4, DT);
    lab.step(DT);
    time += DT;
    const found = lab.hits();
    for (let i = 0; i < found.length; i += 7) hits += Number(found[i] >= doll && found[i] < doll + 11 && balls.includes(found[i + 1]));
    dirty = true;
  }

  function draw() {
    const { lab } = scene;
    const goal = lab.clipPose(clip.value, time, FEET);
    const places = scene.places();
    const extra = [];
    let off = 0;
    for (let i = 0; i < 11; i++) {
      const [at, turn] = [[...goal.subarray(7 * i, 7 * i + 3)], [...goal.subarray(7 * i + 3, 7 * i + 7)]];
      off += Math.hypot(...sub(at, places[doll + i].at)) / 11;
      extra.push({ mesh: scene.bodies[doll + i].mesh, at, turn, color: mix(colors.s3, colors.stage, 0.3), cover: 0.22 });
    }
    view.clear();
    scene.render({ extra: ghost.checked && off > 0.01 ? extra : [] });
    view.flush();
    const asleep = lab.sleeping().subarray(doll, doll + 11).reduce((sum, v) => sum + v, 0);
    numbers.set({ off: `${Math.round(100 * off)} cm`, hits: String(hits), sleeping: `${asleep} of 11` });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
