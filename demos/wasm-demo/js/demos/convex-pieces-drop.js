// The same things fall twice. On the left, a solid collides with one hull, on the right with pieces.

import { View, colors, mix } from "../view.js";
import { Solids, solid } from "../solids.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { look, plain, tone } from "../convex-pieces.js";
import { add, axisAngle, rotate, scale, sub, vectors } from "../math.js";

const DENSITY = 300;
const BALL = 0.145;
const PEG = { radius: 0.17, height: 1.5 };
const SCENES = {
  mug: {
    name: "Balls in a mug", count: 24, pause: 0.25, where: "In the mug",
    view: { target: [0.1, 0.8, 0], fit: [1.5, 1.35], yaw: 0.35, pitch: 0.72 },
    puzzle: "On the left, the balls cannot get into the mug. Its hull has a lid that you do not see.",
  },
  ring: {
    name: "Rings on a peg", count: 3, pause: 1.2, where: "On the peg",
    view: { target: [0, 0.85, 0], fit: [1.75, 1.4], yaw: 0.35, pitch: 0.42 },
    puzzle: "On the left, the rings land on the peg like plates. Their hull has no hole.",
  },
};
/** Uneven, but the same every time. */
const uneven = (i, size) => [size * Math.sin(12.9 * i + 1), 0, size * Math.cos(7.7 * i)];

export function mount(root, { ConvexLab, PhysicsWorld, TriMesh, dentedSolid }) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "mug", () => restart());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const say = caption(root);
  const bar = controls(root);
  const most = bar.slider("Most pieces on the right", { min: 2, max: 24, value: 16 }, () => restart());
  const shown = bar.toggle("Show what collides", false);
  iconButton(bar, "drop", "Drop them again", () => restart());
  const sides = [
    side("One hull", "A solid that collides with one hull around it"),
    side("Convex pieces", "The same solid, but it collides with its convex pieces"),
  ];
  let mesh = null;
  let rim = 0;
  let clock = 0;

  function side(name, label) {
    const box = h("div", {}, h("h3", {}, name));
    pair.append(box);
    const view = new View(stage(box, label), SCENES.mug.view);
    const numbers = readouts(box, { inside: "Inside", pieces: "Pieces" });
    const solids = new Solids(view);
    return {
      view, solids, numbers, title: box.querySelector("dt"), world: null, lab: null, pieces: [],
      ball: look(TriMesh.ball(BALL, 2)).mesh, peg: look(TriMesh.cylinder(PEG.radius, PEG.height / 2, 32)).mesh,
    };
  }

  function restart() {
    const { view, where } = SCENES[scene.value];
    const raw = dentedSolid(scene.value);
    const heights = vectors(raw.positions).map((p) => p[1]);
    const low = Math.min(...heights);
    rim = Math.max(...heights) - low;
    mesh?.free();
    mesh = raw.moved([scene.value === "mug" ? 0.2 : 0, -low, 0]);
    raw.free();
    clock = 0;
    sides.forEach((s, right) => {
      s.world?.free();
      s.lab?.free();
      if (s.whole) s.solids.free(s.whole);
      s.pieces.forEach((p) => s.solids.free(p.mesh));
      s.world = new PhysicsWorld();
      s.world.addGround(0);
      s.lab = new ConvexLab(mesh, right ? most.value : 1, 0.004, 28);
      while (s.lab.cut().length);
      while (s.lab.join().length);
      s.lab.settle();
      s.pieces = Array.from(s.lab.ids(), (_, i) => look(s.lab.piece(i)));
      Object.assign(s, { copies: [], balls: [], whole: null });
      if (scene.value === "mug") copy(s);
      else s.world.addCapsule([0, PEG.height / 2, 0], PEG.radius, PEG.height / 2 - PEG.radius, 0);
      s.title.textContent = where;
      s.numbers.set({ pieces: s.pieces.length });
      Object.assign(s.view, view);
      s.view.resize();
    });
  }

  function pose({ world }, body) {
    const t = world.transforms().subarray(7 * body, 7 * body + 7);
    return { place: [...t.subarray(0, 3)], turn: [...t.subarray(3)] };
  }

  /** Adds the solid once more. The place of a body is its center of mass, so its picture has to move there. */
  function copy(s) {
    const body = s.lab.addBody(s.world, mesh, DENSITY);
    if (!s.whole) {
      s.center = pose(s, body).place;
      s.whole = plain(solid(vectors(mesh.positions).map((p) => sub(p, s.center)), mesh.indices));
    }
    s.copies.push(body);
    return body;
  }

  function release(s, i) {
    if (scene.value === "mug") {
      s.balls.push(s.world.addSphere(add([0, 2.15, 0], uneven(i, 0.13)), BALL, 0.5));
      return;
    }
    const body = copy(s);
    s.world.setPosition(body, add([0, 2.3, 0], uneven(i, 0.12)));
    s.world.setOrientation(body, axisAngle([1, 0, 0.5], 0.16 * (i % 2 ? 1 : -1)));
  }

  /** How many balls are in the mug, or how many rings are around the peg. */
  function inside(s) {
    if (scene.value === "ring") return s.copies.filter((b) => around(pose(s, b).place)).length;
    const { place, turn } = pose(s, s.copies[0]);
    const back = [turn[0], -turn[1], -turn[2], -turn[3]];
    return s.balls.filter((b) => {
      const [x, y, z] = add(rotate(back, sub(pose(s, b).place, place)), s.center);
      return Math.hypot(x, z) < 0.5 && y > 0 && y < rim;
    }).length;
  }
  const around = ([x, y, z]) => Math.hypot(x, z) < 0.6 && y < PEG.height - 0.05;

  function draw(s) {
    const items = [];
    for (const body of s.copies) {
      const { place, turn } = pose(s, body);
      if (!shown.checked) items.push({ mesh: s.whole, place, turn, color: colors.s1 });
      else s.pieces.forEach((p, i) => items.push({ mesh: p.mesh, place: sub(place, rotate(turn, s.center)), turn, color: tone(i) }));
    }
    for (const body of s.balls) items.push({ mesh: s.ball, ...pose(s, body), color: colors.s2 });
    if (scene.value === "ring") items.push({ mesh: s.peg, place: [0, PEG.height / 2, 0], color: mix(colors.muted, colors.stage, 0.4) });
    s.view.clear();
    s.view.floor(3, 0.5);
    s.solids.draw(items, { shadows: true });
    s.view.flush();
  }

  restart();
  return {
    frame(dt) {
      const { count, pause, puzzle } = SCENES[scene.value];
      const next = Math.floor(clock / pause);
      clock += dt;
      const goal = Math.min(count, Math.floor(clock / pause));
      for (const s of sides) {
        for (let i = next; i < goal; i++) release(s, i);
        s.world.advance(dt);
        s.numbers.set({ inside: `${inside(s)} of ${count}` });
        draw(s);
      }
      say(shown.checked ? "These are the shapes that the physics tests against each other." : puzzle);
    },
  };
}
