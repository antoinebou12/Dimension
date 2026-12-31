// How particles bring their mass to a grid: every particle hands out, or every node collects.

import { colors, fade } from "../view.js";
import { box, head, letters, setHeight, sheet, stroke } from "../flat.js";
import { caption, choice, legend, player, readouts } from "../ui.js";

const [WIDTH, HEIGHT] = [9, 5]; // nodes
const AT_ONCE = 4;
/** In cells. The order is the one of the memory, cell by cell. */
const PLACES = [
  [1.3, 1.2], [1.7, 1.6], [2.2, 1.3], [2.6, 1.8], [3.3, 1.4], [3.8, 1.1], [4.4, 1.6], [5.2, 1.3],
  [1.2, 2.3], [1.8, 2.7], [2.4, 2.2], [2.9, 2.8], [3.6, 2.3], [1.4, 3.2], [2.1, 3.4], [6.6, 2.7],
];

export function mount(root, { nodeShares }) {
  const way = choice(root, "Who works", [["scatter", "Particles hand out"], ["gather", "Nodes collect"]], "scatter", () => solve());
  const view = sheet(root, "Particles between the nodes of a grid, and who writes to whom");
  const steps = player(root, { label: "Group", interval: 1.1, onChange: () => (view.dirty = true) });
  const say = caption(root);
  legend(root, [["s1", "Workers of this group"], ["s2", "Nodes that two workers want to change at once"], ["s3", "What a node has so far"]]);
  const numbers = readouts(root, { workers: "Workers", looks: "Looks at a particle", writes: "Writes to a node", clashes: "Clashes" });
  const shares = [];
  const flat = Array.from(nodeShares(Float64Array.from(PLACES.flat()), WIDTH));
  for (let i = 0; i < PLACES.length; i++) shares.push(Array.from({ length: 9 }, (_, k) => flat.slice(18 * i + 2 * k, 18 * i + 2 * k + 2)));
  let groups = [];

  /** A node looks at all particles in the 4 × 4 cells around it, because it does not know who reaches it. */
  function seen(node) {
    const [x, y] = [node % WIDTH, Math.floor(node / WIDTH)];
    return PLACES.map((_, i) => i).filter((i) => Math.abs(Math.floor(PLACES[i][0]) - x + 0.5) < 2 && Math.abs(Math.floor(PLACES[i][1]) - y + 0.5) < 2);
  }

  function solve() {
    const scatter = way.value === "scatter";
    const count = scatter ? PLACES.length : WIDTH * HEIGHT;
    groups = Array.from({ length: Math.ceil(count / AT_ONCE) }, (_, g) => {
      const workers = Array.from({ length: Math.min(AT_ONCE, count - AT_ONCE * g) }, (_, k) => AT_ONCE * g + k);
      const writes = new Map();
      for (const i of workers) for (const node of scatter ? shares[i].map(([n]) => n) : [i]) writes.set(node, (writes.get(node) ?? 0) + 1);
      return { workers, writes, clashes: [...writes.values()].reduce((sum, n) => sum + n - 1, 0) };
    });
    const looks = scatter ? count : groups.flatMap(({ workers }) => workers).reduce((sum, n) => sum + seen(n).length, 0);
    numbers.set({ workers: count, looks, writes: scatter ? 9 * count : count, clashes: groups.reduce((sum, g) => sum + g.clashes, 0) });
    steps.setMax(groups.length);
    view.dirty = true;
  }

  function draw() {
    const c = view.context;
    const { step } = steps;
    const scatter = way.value === "scatter";
    const unit = Math.min(74, (view.width - 24) / (WIDTH - 1 + 0.8));
    const [left, top] = [(view.width - unit * (WIDTH - 1)) / 2, 0.45 * unit + 6];
    setHeight(view, 2 * top + unit * (HEIGHT - 1));
    const at = ([x, y]) => [left + x * unit, top + y * unit];
    const node = (n) => at([n % WIDTH, Math.floor(n / WIDTH)]);
    view.clear();
    for (let j = 0; j < HEIGHT; j++) stroke(c, [at([0, j]), at([WIDTH - 1, j])], colors.line, 1);
    for (let i = 0; i < WIDTH; i++) stroke(c, [at([i, 0]), at([i, HEIGHT - 1])], colors.line, 1);

    const done = new Set(groups.slice(0, step).flatMap(({ workers }) => workers));
    const mass = new Float64Array(WIDTH * HEIGHT);
    shares.forEach((list, i) => list.forEach(([n, weight]) => (mass[n] += (scatter ? done.has(i) : done.has(n)) ? weight : 0)));
    const now = groups[step - 1];
    mass.forEach((m, n) => {
      const [x, y] = node(n);
      const clash = scatter && now?.writes.get(n) > 1;
      const own = !scatter && now?.workers.includes(n);
      const size = 0.1 * unit + 0.27 * unit * Math.sqrt(Math.min(m, 1.6) / 1.6);
      box(c, x - size, y - size, 2 * size, 2 * size, { fill: m > 0 ? fade(colors.s3, 0.35) : colors.stage, stroke: clash ? colors.s2 : own ? colors.s1 : m > 0 ? colors.s3 : colors.muted, line: clash || own ? 3 : 1.2, radius: 3 });
    });
    if (now && scatter) {
      for (const i of now.workers) {
        for (const [n] of shares[i]) arrow(c, at(PLACES[i]), node(n), fade(now.writes.get(n) > 1 ? colors.s2 : colors.s1, 0.8), unit);
      }
    }
    if (now && !scatter) {
      for (const n of now.workers) {
        for (const i of seen(n)) {
          const useful = shares[i].some(([other]) => other === n);
          if (useful) arrow(c, at(PLACES[i]), node(n), fade(colors.s1, 0.8), unit);
          else stroke(c, [at(PLACES[i]), node(n)], fade(colors.muted, 0.5), 1, { dash: [3, 4] });
        }
      }
    }
    PLACES.forEach((place, i) => {
      const own = scatter && now?.workers.includes(i);
      c.beginPath();
      c.arc(...at(place), 0.13 * unit, 0, 2 * Math.PI);
      c.fillStyle = own ? colors.s1 : colors.shape;
      c.fill();
      c.strokeStyle = colors.stage;
      c.lineWidth = 1.5;
      c.stroke();
      if (unit > 50) letters(c, i, ...at(place), { size: 0.15 * unit, color: own ? "#fff" : colors.ink });
    });
    say(words(scatter, step, now));
  }

  function arrow(c, a, b, color, unit) {
    const far = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    const end = [0, 1].map((k) => b[k] + ((a[k] - b[k]) * Math.min(0.16 * unit, 0.5 * far)) / far);
    stroke(c, [a, end], color, 1.5);
    head(c, a, end, color, 6);
  }

  function words(scatter, step, now) {
    if (!step) return "Each particle has to give a part of its mass and its push to the nine nodes around it.";
    if (step === groups.length) {
      return scatter ? "Done. Everybody only touched what they needed, but many writes went to the same node at the same time. That needs special care, see below."
        : "Done, with the same result and without a clash. But the nodes looked at many particles for nothing, and most of them had nothing to do at all.";
    }
    if (scatter) return `${AT_ONCE} particles write at the same time. ${now.clashes ? `${now.clashes} of their ${9 * now.workers.length} writes go to a node that another one is just changing.` : ""}`;
    return "Each node looks through the particles in the cells around it, and only changes itself. A dashed line is a look at a particle that is too far away.";
  }

  solve();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
