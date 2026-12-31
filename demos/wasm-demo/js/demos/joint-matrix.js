// Which numbers the solver of all joints stores, for a chain, a tree and a net.

import { View, WorldPainter, colors, fade, sequential } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const BAR = 0.35;

/** Bars between numbered knots. The first bars at each fixed knot hang from a body that never moves. */
const MACHINES = {
  chain: {
    name: "Chain",
    say: "Each joint has two neighbors, one above and one below. The band is six numbers wide, however long the chain is.",
    bars: (n) => Array.from({ length: n }, (_, k) => [[0, -k], [0, -k - 1]]),
    fixed: ([, y]) => y === 0,
  },
  tree: {
    name: "Tree",
    say: "Branches only meet at the joint they grow from. Each branch has its own part of the matrix.",
    bars: (n) => {
      const bars = [[[0, 0], [0, -1]]];
      for (let k = 1; bars.length < n; k++) {
        const [x, y] = bars[k - 1][1];
        const wide = 2 ** (1.5 + y * 0.9);
        for (const side of [-1, 1]) if (bars.length < n) bars.push([[x, y], [x + side * wide, y - 1]]);
      }
      return bars;
    },
    fixed: ([, y]) => y === 0,
  },
  net: {
    name: "Net",
    say: "In a net, each knot joins up to four bars, and there are many ways around. The band has to be as wide as the net.",
    bars: (n) => {
      const wide = Math.max(2, Math.round(Math.sqrt(n / 2)));
      const bars = [];
      for (let y = 0; bars.length < n; y++) {
        for (let x = 0; x < wide && bars.length < n; x++) bars.push([[x - (wide - 1) / 2, -y], [x - (wide - 1) / 2, -y - 1]]);
        for (let x = 0; x + 1 < wide && bars.length < n; x++) bars.push([[x - (wide - 1) / 2, -y - 1], [x + 1 - (wide - 1) / 2, -y - 1]]);
      }
      return bars;
    },
    fixed: ([, y]) => y === 0,
  },
};

function build(wasm, machine, count) {
  const world = new wasm.PhysicsWorld();
  const top = world.addBox([0, 0.05, 0], [0.02, 0.02, 0.02], 0);
  const knots = new Map();
  const place = ([x, y]) => [x * BAR, y * BAR, 0];
  let [low, wide] = [0, 0.5];
  for (const [a, b] of machine.bars(count)) {
    const [p, q] = [place(a), place(b)];
    const half = 0.5 * Math.hypot(q[0] - p[0], q[1] - p[1]);
    const angle = Math.atan2(q[0] - p[0], p[1] - q[1]);
    const bar = world.addBox([(p[0] + q[0]) / 2, (p[1] + q[1]) / 2, 0], [0.03, 0.86 * half, 0.03], 0.5);
    world.setOrientation(bar, [Math.cos(angle / 2), 0, 0, Math.sin(angle / 2)]);
    for (const [knot, at] of [[a, p], [b, q]]) {
      const key = knot.map((v) => v.toFixed(3)).join();
      if (machine.fixed(knot)) world.addBallJoint(top, bar, at);
      else if (knots.has(key)) world.addBallJoint(knots.get(key), bar, at);
      else knots.set(key, bar);
    }
    low = Math.min(low, q[1]);
    wide = Math.max(wide, Math.abs(q[0]) / BAR);
  }
  world.jointSolver = "direct";
  world.step(1e-4);
  return { world, low, wide: wide * BAR };
}

export function mount(root, wasm) {
  const which = choice(root, "Machine", Object.entries(MACHINES).map(([id, m]) => [id, m.name]), "chain", () => rebuild());
  const row = h("div", { class: "pair" });
  root.append(row);
  const [left, right] = [row.appendChild(h("div")), row.appendChild(h("div"))];
  const view = new View(stage(left, "The bars and their joints"), { yaw: 0.25, pitch: 0.08 });
  const grid = new View(stage(right, "The matrix. Colored places are stored, and darker ones hold larger numbers."), { flat: true, orbit: false });
  const say = caption(root);
  const bar = controls(root);
  const count = bar.slider("Bars", { min: 3, max: 40, value: 14 }, () => rebuild());
  const numbers = readouts(root, { joints: "Joints", rows: "Equations", stored: "Numbers stored", full: "With all zeros" });
  let made, columns, factor, largest;

  function rebuild() {
    made?.world.free();
    const machine = MACHINES[which.value];
    made = build(wasm, machine, count.value);
    made.painter = new WorldPainter(made.world, { colorOf: (i) => (i === 0 ? colors.shape : colors.s1) });
    columns = wasm.jointColumns(made.world);
    factor = wasm.jointFactor(made.world);
    largest = factor.reduce((most, x) => Math.max(most, Number.isFinite(x) ? Math.abs(x) : 0), 1e-9);
    Object.assign(view, { target: [0, made.low / 2, 0], fit: [1.15 * made.wide, 0.6 * -made.low + 0.1] });
    view.resize();
    const n = columns.length;
    numbers.set({ joints: n / 3, rows: n, stored: factor.length, full: (n * (n + 1)) / 2 });
    say(machine.say);
    draw();
  }

  function drawMatrix() {
    const { context: c, width, height } = grid;
    const n = columns.length;
    const size = Math.min(width, height) - 24;
    const cell = size / n;
    const [x0, y0] = [(width - size) / 2, (height - size) / 2];
    grid.clear();
    c.fillStyle = fade(colors.muted, 0.12);
    c.fillRect(x0, y0, size, size);
    let at = 0;
    for (let i = 0; i < n; i++) {
      for (let j = columns[i]; j <= i; j++, at++) {
        const share = Math.abs(factor[at]) / largest;
        c.fillStyle = Number.isFinite(share) ? sequential(0.18 + 0.82 * Math.sqrt(share)) : colors.stage;
        c.fillRect(x0 + j * cell, y0 + i * cell, Math.max(cell - (cell > 4 ? 0.6 : 0), 0.7), Math.max(cell - (cell > 4 ? 0.6 : 0), 0.7));
      }
    }
    c.strokeStyle = colors.muted;
    c.strokeRect(x0 - 0.5, y0 - 0.5, size + 1, size + 1);
  }

  function draw() {
    view.clear();
    made.painter.draw(view, { sleeping: false });
    view.flush();
    drawMatrix();
  }

  rebuild();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty && !grid.dirty) return;
      draw();
      view.dirty = grid.dirty = false;
    },
  };
}
