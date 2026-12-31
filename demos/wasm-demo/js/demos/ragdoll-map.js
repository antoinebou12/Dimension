// The same person twice: many bones for the picture inside of the few that the simulation knows.

import { View, colors, mix } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { WorldScene, clock, toward } from "../world-scene.js";
import { pullable } from "../joint-scene.js";
import { iconButton } from "../icons.js";
import { DOLL_LOOK } from "../doll.js";
import { solid } from "../solids.js";
import { scale, add, sub } from "../math.js";

const DT = 1 / 60;
const FEET = [0, 0, 0];

/** A bone along the y axis with a length of 1, thickest near its start. */
const bone = () => solid([[0, -0.5, 0], [1, -0.3, 0], [0, -0.3, 1], [-1, -0.3, 0], [0, -0.3, -1], [0, 0.5, 0]].map(([x, y, z]) => [0.12 * x, y, 0.12 * z]),
  [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1, 5, 2, 1, 5, 3, 2, 5, 4, 3, 5, 1, 4]);

export function mount(root, { WorldLab, DollMap }) {
  const canvas = stage(root, "A person that waves and then falls. Inside of its eleven capsules are nineteen thin bones. Pull it with the pointer.", "tall");
  legend(root, [["s2", "Bone with a partner"], ["s3", "Bone without one"]]);
  const say = caption(root);
  const numbers = readouts(root, { few: "Bodies", many: "Bones", gap: "Largest gap in the spine" });
  const bar = controls(root);
  const skin = bar.slider("Capsules", { min: 0, max: 100, step: 5, value: 30, format: (v) => `${v} %` }, () => (dirty = true));
  iconButton(bar, "drop", "Let it fall", () => (limp ? load() : (limp = true)));
  const map = new DollMap();
  const partners = map.partners();
  const view = new View(canvas, { target: [0, 0.95, 0], fit: [1.9, 1.1], yaw: -0.3, pitch: 0.12 });
  const scene = new WorldScene(view, { low: [-3, 0, -3], high: [3, 2.4, 3], tiles: 2, soft: 0.2 });
  const due = clock(DT);
  let doll = 0;
  let limp = false;
  let time = 0;
  let dirty = true;
  pullable(view, () => scene, 500);

  function load() {
    scene.load(new WorldLab());
    scene.floor();
    doll = scene.lab.addDoll(FEET);
    scene.dress("s1", 5);
    DOLL_LOOK.forEach((color, i) => (scene.bodies[doll + i].color = color));
    [limp, time] = [false, 0];
    dirty = true;
  }

  function step() {
    scene.lab.moveDoll(limp ? "limp" : "chased", "wave", time, FEET, 0.4, 0, DT);
    scene.lab.step(DT);
    time += DT;
    dirty = true;
  }

  function draw() {
    const poses = scene.lab.poses().subarray(7 * doll, 7 * (doll + 11));
    const ends = map.drawn(poses);
    const extra = [];
    let gap = 0;
    partners.forEach((has, i) => {
      const [a, b] = [[...ends.subarray(6 * i, 6 * i + 3)], [...ends.subarray(6 * i + 3, 6 * i + 6)]];
      const way = sub(b, a);
      const size = Math.round(100 * Math.hypot(...way)) / 100;
      const mesh = scene.shape(`bone ${size}`, () => {
        const { points, triangles } = bone();
        return solid(points.map(([x, y, z]) => [x * Math.max(size, 0.18), y * size, z * Math.max(size, 0.18)]), triangles);
      });
      extra.push({ mesh, at: scale(add(a, b), 0.5), turn: toward(way), color: has ? colors.s2 : colors.s3 });
      if (i < 6) gap = Math.max(gap, Math.hypot(...sub(b, [...ends.subarray(6 * i + 6, 6 * i + 9)])));
    });
    scene.bodies.slice(doll, doll + 11).forEach((body) => (body.cover = Math.min(1, 0.01 * skin.value)));
    view.clear();
    scene.render({ extra, colorOf: (i) => (i >= doll && !skin.value ? null : i >= doll && skin.value < 100 ? mix(colors.s1, colors.stage, 0.25) : undefined) });
    view.flush();
    numbers.set({ few: "11", many: String(partners.length), gap: `${Math.round(1000 * gap)} mm` });
    say(limp ? "The capsules fell, and the thin bones came along. The spine has four bones between hips and chest, and the simulation does not know them. They share the bend."
      : "Now the movement leads and the capsules follow. Let the person fall to turn the direction around.");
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
