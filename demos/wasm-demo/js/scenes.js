// Scenes for comparing solvers. Each `build` fills a PhysicsWorld and is fully repeatable.

/** A chain of links from a fixed point, with an optional load at its end. */
export function chain(world, { links = 6, load = 0, start = [0, 3.4, 0], direction = [1, 0, 0] }) {
  const size = 0.24;
  const at = (t) => start.map((c, k) => c + direction[k] * t);
  let last = world.addBox(start, [0.1, 0.1, 0.1], 0);
  for (let i = 0; i < links; i++) {
    const link = world.addBox(at((2 * i + 1) * size), direction[0] ? [size * 0.9, 0.07, 0.07] : [0.07, size * 0.9, 0.07], 1);
    world.addBallJoint(last, link, at(2 * i * size));
    last = link;
  }
  if (load) {
    const ball = world.addSphere(at(2 * links * size + 0.3), 0.3, load);
    world.addBallJoint(last, ball, at(2 * links * size));
  }
}

export const SCENES = {
  heavy: {
    name: "Heavy box on light ones",
    note: "Four boxes of 1 kg carry one of 100 kg.",
    fit: [1.8, 1.75],
    target: [0, 1.4, 0],
    measure: "overlap",
    build(world) {
      world.addGround(0);
      for (let i = 0; i < 4; i++) world.addBox([0, 0.25 + 0.5 * i, 0], [0.25, 0.25, 0.25], 1);
      world.addBox([0, 2.45, 0], [0.45, 0.45, 0.45], 100);
    },
  },
  load: {
    name: "Heavy ball on a chain",
    note: "Six links of 1 kg hold a ball of 50 kg that swings down.",
    fit: [3.7, 2.7],
    target: [0, 1.9, 0],
    measure: "joint",
    build(world) {
      chain(world, { load: 50 });
    },
  },
  pyramid: {
    name: "Pyramid",
    note: "36 boxes. Every contact depends on all contacts below it.",
    fit: [2.6, 1.9],
    target: [0, 1.4, 0],
    measure: "overlap",
    build(world) {
      world.addGround(0);
      const n = 8;
      for (let y = 0; y < n; y++)
        for (let x = 0; x < n - y; x++) world.addBox([(x - (n - y - 1) / 2) * 0.54, 0.2 + 0.4 * y, 0], [0.26, 0.2, 0.26], 1);
    },
  },
  swing: {
    name: "Swinging chain",
    note: "Nothing brakes this chain. A perfect solver would keep its energy forever.",
    fit: [3.4, 2.5],
    target: [0, 2, 0],
    measure: "energy",
    build(world) {
      chain(world, { links: 5, load: 5 });
    },
  },
  crash: {
    name: "Ball into a wall",
    note: "A ball of 20 kg hits a wall of light boxes at 14 m/s.",
    fit: [4.4, 2.6],
    target: [0.6, 1.3, 0],
    measure: "overlap",
    build(world) {
      world.addGround(0);
      for (let y = 0; y < 5; y++)
        for (let z = 0; z < 4; z++) {
          const shift = y % 2 ? 0.3 : 0;
          world.addBox([0.5, 0.25 + 0.5 * y, (z - 1.5) * 0.6 + shift - 0.15], [0.2, 0.25, 0.29], 1);
        }
      const ball = world.addSphere([-3.6, 0.9, 0], 0.4, 20);
      world.setVelocity(ball, [14, 1.5, 0], [0, 0, 0]);
    },
  },
};

export const SOLVERS = [
  { id: "soft-step", name: "Soft step", color: "s1" },
  { id: "xpbd", name: "XPBD", color: "s2" },
  { id: "avbd", name: "AVBD", color: "s3" },
];
