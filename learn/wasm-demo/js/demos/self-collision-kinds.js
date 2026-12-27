// Self-collision in four kinds of physics, each with and without it, and the lines that turn it on.

import { View, colors, mix } from "../view.js";
import { Stopwatch, algorithm, caption, choice, controls, digits, h, millimeters, readouts, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { JointScene, pullable } from "../joint-scene.js";
import { RopeScene } from "../rope-scene.js";
import { Skin, Solids } from "../solids.js";
import { ragdoll } from "../ragdoll.js";
import { vectors } from "../math.js";

const FRAME = 1 / 60;
const LANES = [[true, "With self-collision", "s1"], [false, "Without", "s2"]];

/** The jelly: three levels, joined on the right and then on the left. */
const CELLS = [6, 9, 2];
const filled = (x, y) => (y % 4 === 0 ? 1 : Number(x === (y < 4 ? 5 : 0)));

/**
 * `make` starts a simulation and returns what a lane needs: `step`, `items` for `Solids`, `worst` for
 * the readout, and `free`.
 */
const KINDS = {
  rope: {
    name: "Rope",
    look: { target: [0, 0.1, 0], fit: [0.32, 0.27], yaw: 0.5, pitch: 0.4 },
    text: "A rope falls on the floor and makes a pile. Each turn has to lie on the one before. Without self-collision, the whole pile is as flat as one rope.",
    code: [["*let mut* rope = Rope::new(points, radius, mass);"], ["rope.self_collision = *true*;", "skips what is nearer than π · radius along the rope"], ["rope.friction = 0.5;", "or the pile flows apart"]],
    make({ RopeLab }, solids, feels, color) {
      const count = 90;
      const [piece, radius] = [0.03, 0.016];
      // The rope starts as a spiral that stands on the floor.
      const turn = 0.22;
      const rise = 0.35 * piece;
      const flat = Math.sqrt(piece ** 2 - rise ** 2);
      const size = flat / (2 * Math.sin(turn / 2));
      const points = Array.from({ length: count }, (_, i) => [size * Math.cos(turn * i), 0.03 + rise * i, size * Math.sin(turn * i)]).flat();
      const scene = new RopeScene(RopeLab, solids, points, radius, 0.4);
      scene.lab.setSteps(30, 1.5, 0.2);
      scene.lab.setWorld(9.81, 0);
      scene.lab.setSurface(feels, 0.5);
      return {
        step: () => scene.lab.step(FRAME),
        items: () => [scene.item(colors[color])],
        worst: () => `${millimeters(Math.max(0, scene.lab.deepestOverlap()))} deep`,
        free: () => scene.free(),
      };
    },
  },
  body: {
    name: "Body with joints",
    look: { target: [0, 0.4, 0.35], fit: [1.15, 0.85], yaw: 0.9, pitch: 0.3 },
    text: "Every part is a rod with round ends. The body falls on the floor, and arms and legs must not go through the chest. Parts that share a joint are skipped, because they always touch there. You can pull the body.",
    code: [["machine.self_collision = *true*;", "skips the two bodies of each joint"], ["machine.ignore_overlaps();", "and what overlaps from the start"], ["machine.friction = 0.5;"]],
    make({ JointLab }, solids, feels) {
      const scene = new JointScene(JointLab, solids);
      const { chest, hands, feet } = ragdoll(scene, 0.35);
      const { lab } = scene;
      lab.setSteps(20, 0.3);
      lab.setFloor(0, 0.5);
      lab.ignoreOverlaps();
      lab.setSelfCollision(feels);
      lab.kick(chest, [0, 0, 0.6], [5, 1, 0]);
      hands.forEach((hand, i) => lab.kick(hand, [i ? -5 : 5, 0, -1], [0, 0, 0]));
      feet.forEach((foot, i) => lab.kick(foot, [i ? -3 : 3, 0, 0], [0, 0, 0]));
      return {
        scene,
        step: () => lab.step(FRAME),
        items: () => scene.places().flatMap(({ at, turn }, i) => scene.bodies[i].parts.map((part) => ({ mesh: part.mesh, place: at, turn, color: colors[part.color] }))),
        worst: () => `${millimeters(Math.max(0, lab.deepestOverlap()))} deep`,
        free: () => scene.free(),
      };
    },
  },
  cloth: {
    name: "Cloth",
    look: { target: [0, 0.14, 0], fit: [0.3, 0.27], yaw: 0.75, pitch: 0.25 },
    text: "A ribbon falls into folds. Its points are balls that keep a distance, and only points that are neighbors at rest may be closer. A speed limit stops them from jumping through the cloth in one small step.",
    code: [["cloth.thickness = 0.018;", "a bit less than the distance of two points"], ["cloth.self_collision = *true*;", "skips what is near at rest"], ["cloth.friction = 0.4;"]],
    make({ ClothLab }, solids, feels, color) {
      const lab = new ClothLab(14, 64, 0.02, 0.7, true);
      lab.setFloor(0.5 * lab.thickness);
      lab.setSteps(12, 1);
      lab.setBending(0.1);
      lab.setSurface(feels, 0.4);
      const skin = new ClothSkin(lab.triangles(), lab.positions());
      return {
        step: () => lab.step(FRAME),
        items() {
          skin.move(lab.positions());
          return [{ mesh: skin, color: colors[color], core: mix(colors[color], colors.stage, 0.45) }];
        },
        worst: () => `${lab.crossedPairs()} pairs crossed`,
        free() {
          solids.free(skin);
          lab.free();
        },
      };
    },
  },
  soft: {
    name: "Soft body",
    look: { target: [0, 0.27, 0], fit: [0.62, 0.45], yaw: 0.35, pitch: 0.2 },
    text: "This letter of jelly is too soft for its own weight, so its levels sink onto each other. The corners of the mesh feel the triangles of its own skin. Red corners are inside of the jelly, where they do not belong.",
    code: [["*let* jelly = world.add_soft_mesh(points, mesh, …);"], ["world.state.soft_bodies[jelly].self_collision = *true*;", "skips triangles that are near at rest"]],
    make({ PhysicsWorld, verticesInside }, solids, feels, color) {
      const world = new PhysicsWorld();
      const cells = new Uint8Array(CELLS[0] * CELLS[1] * CELLS[2]);
      cells.forEach((_, i) => (cells[i] = filled(i % CELLS[0], Math.floor(i / CELLS[0]) % CELLS[1])));
      world.addGround(0);
      world.addSoftCells([0, 0.5, 0], CELLS, cells, 0.1, 1000, 1.5e4, 0.3);
      world.setSoftDamping(0, 5);
      world.setSoftSelfCollision(0, feels);
      const surface = world.softSurface(0);
      const tetrahedra = world.softTetrahedra(0);
      const skin = new Skin(surface, new Uint8Array(surface.length / 3), world.particles());
      let inside = [];
      return {
        step() {
          world.step(FRAME);
          inside = verticesInside(world.particles(), tetrahedra);
        },
        items() {
          skin.move(world.particles());
          return [{ mesh: skin, color: colors[color] }];
        },
        marks() {
          const points = vectors(world.particles());
          return [...inside].map((v) => points[v]);
        },
        worst: () => `${inside.length} corners`,
        free() {
          solids.free(skin);
          world.free();
        },
      };
    },
  },
};
/** After this many seconds everything lies still. */
const DURATION = 6;
const NOTHING = { places: () => [], bodies: [] };

export function mount(root, wasm) {
  const kind = choice(root, "Kind of physics", Object.entries(KINDS).map(([id, k]) => [id, k.name]), "rope", () => restart());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = LANES.map(([feels, name, color]) => {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    pair.append(cell);
    const view = new View(stage(cell, `Something that folds onto itself. ${name}.`), {});
    const lane = { feels, color, view, solids: new Solids(view), watch: new Stopwatch(), sim: null };
    lane.numbers = readouts(cell, { worst: "Inside of itself", time: "Computing time for a picture" });
    pullable(view, () => lane.sim?.scene ?? NOTHING, 300);
    return lane;
  });
  const say = caption(root);
  const code = h("div");
  root.append(h("h3", {}, "This turns it on"), code);
  const bar = controls(root);
  bar.button("Let it fall again", () => restart());
  let time = 0;

  function restart() {
    const { look, text, code: lines, make } = KINDS[kind.value];
    for (const lane of lanes) {
      lane.sim?.free();
      lane.sim = make(wasm, lane.solids, lane.feels, lane.color);
      Object.assign(lane.view, look);
      lane.view.resize();
      lane.watch.value = 0;
    }
    code.replaceChildren();
    algorithm(code, lines.map(([line, about = ""]) => [0, line, about]));
    say(text);
    time = 0;
  }

  function draw({ view, solids, sim }) {
    view.clear();
    view.floor(1, 0.25);
    solids.draw(sim.items(), { shadows: true });
    for (const mark of sim.marks?.() ?? []) view.dot(mark, 4, colors.bad, { lift: 20 });
    const hand = sim.scene?.lab.hand() ?? [];
    if (hand.length) view.line([...hand.subarray(0, 3)], [...hand.subarray(3, 6)], colors.ink, 2, { dash: [4, 4], lift: 50 });
    view.flush();
  }

  restart();
  return {
    redraw: () => lanes.forEach((lane) => (lane.view.dirty = true)),
    frame() {
      // A body that you can pull never stops.
      const moves = time < DURATION || Boolean(lanes[0].sim.scene);
      time += FRAME;
      for (const lane of lanes) {
        if (moves) {
          lane.watch.run(() => lane.sim.step());
          lane.numbers.set({ worst: lane.sim.worst(), time: `${digits(lane.watch.value, 2)} ms` });
        }
        if (moves || lane.view.dirty) draw(lane);
        lane.view.dirty = false;
      }
    },
  };
}
