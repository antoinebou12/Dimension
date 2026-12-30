// A steel ball flies into a solid. A hard hit breaks it into pieces that are bodies of their own.

import { View, colors, mix } from "../view.js";
import { table } from "../fields.js";
import { Surface, skin } from "../surface.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { percent } from "../mesh.js";

const SHAPES = [["wall", "Wall"], ["column", "Column"], ["ball", "Ball"]];
const DT = 1 / 60;
/** Seconds until the next throw. */
const PAUSE = 4.5;

export function mount(root, { BreakingScene }) {
  const shape = choice(root, "Solid", SHAPES, "wall", () => load());
  const view = new View(stage(root, "A steel ball flies into a solid that can break", "tall"), { target: [0.4, 0.8, 0], fit: [3.7, 2.1], yaw: -0.5, pitch: 0.24 });
  const surface = new Surface(view);
  const say = caption(root);
  const row = controls(root);
  const speed = row.slider("Speed of the ball", { min: 2, max: 25, value: 14, format: (v) => `${v} m/s` }, () => load());
  const strength = row.slider("Strength", { min: 0.5, max: 8, step: 0.1, value: 2.5, format: (v) => `${v.toFixed(1)} m/s` }, () => load());
  const pieces = row.slider("Pieces", { min: 2, max: 40, value: 18 }, () => load());
  const apart = row.slider("Pull apart", { min: 0, max: 1, step: 0.01, value: 0, format: percent }, () => (dirty = true));
  row.button("Throw again", () => load());
  const out = readouts(root, { hit: "Hardest hit", count: "Pieces", volume: "Volume of all pieces", ball: "Speed of the ball" });

  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let scene = null;
  let time = 0;
  let due = 0;
  let count = 0;
  let triangles = null;
  let dirty = true;

  function load() {
    scene?.free();
    scene = new BreakingScene(shape.value, pieces.value, strength.value, speed.value);
    [time, due, count] = [0, 0, 0];
    if (still) for (let k = 0; k < 40; k++) scene.step();
    dirty = true;
  }

  function show() {
    const positions = scene.positions(apart.value);
    if (triangles?.length !== positions.length / 3) triangles = Uint32Array.from({ length: positions.length / 3 }, (_, i) => i);
    surface.setSkin(skin({ positions, indices: triangles }));
    surface.setValues(scene.kinds());
    if (count !== scene.count) {
      count = scene.count;
      say(count > 1
        ? "The hit was harder than the solid is strong. Each piece has its own mass, and all of them collide. Orange is where it broke."
        : "The solid is still in one piece. Make it weaker or the ball faster to break it.");
    }
    out.set({
      hit: `${scene.hardest.toFixed(1)} m/s`,
      count,
      volume: `${(100 * scene.volume).toFixed(1)} %`,
      ball: `${scene.ballSpeed.toFixed(1)} m/s`,
    });
  }

  function draw() {
    view.clear();
    view.floor(4);
    surface.draw({ palette: table(mix(colors.stage, colors.s1, 0.55), colors.s2, mix(colors.stage, colors.ink, 0.6)) });
    view.flush();
  }

  load();
  return {
    redraw: draw,
    frame(dt) {
      if (!still) {
        time += dt;
        due += dt;
        for (; due >= DT; due -= DT) {
          scene.step();
          dirty = true;
        }
        if (time > PAUSE && !apart.value) load();
      }
      if (dirty) show();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
