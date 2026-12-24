// Everything at once: rigid bodies, water and jelly in one world, with switchable solvers.

import { View, WorldPainter, colors, mix, sequential } from "../view.js";
import { Stopwatch, choice, controls, digits, readouts, stage } from "../ui.js";
import { axisAngle } from "../math.js";

const SCENES = {
  pool: {
    name: "Pool with crates and jelly",
    fit: [2.7, 1.75],
    target: [0, 0.75, 0],
    pool: [1.9, 1.1, 1.1],
    build(world) {
      world.addContainer([0, 1.1, 0], [1.9, 1.1, 1.1]);
      world.addFluidBox([-0.75, 0.66, 0], [13, 7, 12], 0.16, 1000);
      world.addSoftBox([1.05, 1.7, 0.2], [3, 3, 3], 0.17, 450, 3e4, 0.35);
      world.addBox([1.1, 0.25, -0.5], [0.25, 0.25, 0.25], 40);
      world.addBox([-0.9, 1.8, 0.2], [0.28, 0.2, 0.28], 45);
      world.addBox([-0.2, 2.1, -0.3], [0.2, 0.2, 0.2], 25);
      world.addSphere([0.5, 2.4, 0.3], 0.22, 14);
      world.addSphere([-1.3, 2.3, -0.4], 0.17, 60);
      return { softBodies: 1, fluids: 1 };
    },
  },
  pile: {
    name: "Pile",
    fit: [5, 3.2],
    target: [0, 1.6, 0],
    build(world) {
      world.addGround(0);
      for (let i = 0; i < 60; i++) {
        const at = [((i * 7) % 5) * 0.75 - 1.5, 1 + 0.55 * i * 0.55, ((i * 11) % 4) * 0.75 - 1.1];
        if (i % 3 === 0) world.addBox(at, [0.35, 0.28, 0.3], 1);
        if (i % 3 === 1) world.addSphere(at, 0.32, 1);
        if (i % 3 === 2) {
          const body = world.addCapsule(at, 0.22, 0.28, 1);
          world.setOrientation(body, axisAngle([1, 0, 0.4], i));
        }
      }
      return {};
    },
  },
  wreck: {
    name: "Wrecking ball",
    fit: [5.4, 3.3],
    target: [0.4, 2.1, 0],
    build(world) {
      world.addGround(0);
      const hook = world.addBox([-1.5, 6, 0], [0.15, 0.15, 0.15], 0);
      let last = hook;
      const links = 8;
      for (let i = 0; i < links; i++) {
        const link = world.addCapsule([-1.75 - 0.5 * i, 6, 0], 0.07, 0.15, 1);
        world.setOrientation(link, axisAngle([0, 0, 1], Math.PI / 2));
        world.addBallJoint(last, link, [-1.5 - 0.5 * i, 6, 0]);
        last = link;
      }
      const ball = world.addSphere([-1.5 - 0.5 * links - 0.55, 6, 0], 0.55, 40);
      world.addBallJoint(last, ball, [-1.5 - 0.5 * links, 6, 0]);
      for (let y = 0; y < 7; y++)
        for (let x = 0; x < 2; x++)
          for (let z = 0; z < 3; z++)
            world.addBox([0.3 + 0.62 * x, 0.3 + 0.6 * y, 0.62 * (z - 1)], [0.3, 0.3, 0.3], 1);
      return {};
    },
  },
  mixer: {
    name: "Motor and balls",
    fit: [3, 1.9],
    target: [0, 0.8, 0],
    pool: [1.7, 0.9, 1.7],
    build(world) {
      const floor = world.addContainer([0, 0.9, 0], [1.7, 0.9, 1.7]);
      const paddle = world.addBox([0, 0.3, 0], [1.45, 0.2, 0.08], 6);
      world.addHinge(floor, paddle, [0, 0.3, 0], [0, 1, 0]);
      world.addMotor(paddle, floor, [0, 1, 0], 2.5, 400);
      for (let i = 0; i < 46; i++)
        world.addSphere([((i * 5) % 7) * 0.42 - 1.26, 0.9 + 0.12 * i, ((i * 3) % 5) * 0.42 - 0.84], 0.15 + 0.03 * (i % 3), 0.5);
      return {};
    },
  },
};

export function mount(root, { PhysicsWorld }) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([k, s]) => [k, s.name]), "pool", () => rebuild());
  const canvas = stage(root, "A physics scene that you can grab with the pointer", "tall");
  const view = new View(canvas, { pitch: 0.32 });
  const bar = controls(root);
  const solver = bar.select("Rigid bodies", [["soft-step", "Soft step"], ["xpbd", "XPBD"], ["avbd", "AVBD"]], "soft-step", () => applySolvers());
  const soft = bar.select("Soft bodies", [["vbd", "VBD"], ["xpbd", "XPBD"], ["neural", "Neural (NeDO)"]], "vbd", () => applySolvers());
  const contacts = bar.toggle("Show contacts", false);
  bar.button("Start again", () => rebuild());
  const numbers = readouts(root, { bodies: "Bodies and particles", contacts: "Contacts", asleep: "Asleep", time: "Time per step" });

  let world = null;
  let painter = null;
  let grabbed = null;
  let densities = null;
  const watch = new Stopwatch();

  function applySolvers() {
    world.solver = solver.value;
    world.softSolver = soft.value;
    if (soft.value === "neural") {
      world.substeps = 2;
      world.iterations = 8;
    }
  }

  function rebuild() {
    world?.free();
    world = new PhysicsWorld();
    const s = SCENES[scene.value];
    painter = new WorldPainter(world, s.build(world));
    painter.colorOf = (i) => (painter.shapes[4 * i] === 0 ? colors.shape : i % 2 ? colors.s2 : mix(colors.s2, colors.stage, 0.35));
    Object.assign(view, { fit: s.fit, target: s.target });
    view.resize();
    watch.value = 0;
    grabbed = null;
    applySolvers();
  }

  canvas.addEventListener("pointerdown", (e) => {
    const { origin, direction } = view.ray(e);
    const hit = world.raycast(origin, direction);
    if (!hit.length || painter.shapes[4 * hit[0]] === 0) return;
    const at = [hit[2], hit[3], hit[4]];
    grabbed = { body: hit[0], local: world.toLocal(hit[0], at), target: at };
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (grabbed) grabbed.target = view.unproject(e, grabbed.target);
  });
  const release = () => {
    grabbed = null;
    view.busy = false;
  };
  canvas.addEventListener("pointerup", release);
  canvas.addEventListener("pointercancel", release);

  rebuild();
  return {
    frame(dt) {
      if (grabbed) world.drag(grabbed.body, grabbed.local, grabbed.target, 8);
      let steps = 0;
      const before = watch.value;
      const start = performance.now();
      steps = world.advance(dt);
      if (steps) {
        const each = (performance.now() - start) / steps;
        watch.value = before + (each - before) * (before ? 0.05 : 1);
      }
      densities = painter.fluids.length ? world.fluidDensities(0) : null;
      view.clear();
      const pool = SCENES[scene.value].pool;
      if (pool) view.wireBox([-pool[0], 0, -pool[2]], [pool[0], 2 * pool[1], pool[2]], colors.shape, 1.5, { lift: -50 });
      else view.floor(5);
      painter.draw(view, { fluidColor: () => (i) => sequential(0.25 + 0.75 * (densities[i] - 0.45)) });
      if (contacts.checked) painter.contacts(view, 0.15);
      if (grabbed) view.dot(grabbed.target, 6, colors.ink, { lift: 100 });
      view.flush();
      const asleep = world.sleeping().reduce((a, b) => a + b, 0);
      const moving = painter.shapes.filter((k, i) => i % 4 === 0 && k !== 0).length;
      numbers.set({
        bodies: `${moving} and ${world.particles().length / 3}`,
        contacts: world.contacts().length / 7,
        asleep,
        time: `${digits(watch.value, 2)} ms`,
      });
    },
  };
}
