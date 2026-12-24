// A bounding volume hierarchy in 2D: the tree, and the tests that a query makes.

import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";

const [SKIPPED, ENTERED, LEAF] = [0, 1, 2];
const STATE = {
  [SKIPPED]: { color: "s2", text: "The query misses this box, so everything inside is skipped." },
  [ENTERED]: { color: "s1", text: "The query touches this group, so both halves are tested next." },
  [LEAF]: { color: "s3", text: "The query touches this small group, so its objects are tested one by one." },
};

function random(seed) {
  let s = seed;
  return () => {
    s = (s * 16807) % 2147483647;
    return s / 2147483647;
  };
}

function makeBoxes(count) {
  const next = random(42);
  const size = 1.9 / Math.sqrt(count);
  const out = [];
  const centers = Array.from({ length: 7 }, () => [next() * 7.4 - 3.7, next() * 4 - 2]);
  for (let i = 0; i < count; i++) {
    const c = centers[i % centers.length];
    const spread = () => (next() + next() + next() - 1.5) * 1.35;
    const x = Math.min(4.3, Math.max(-4.6, c[0] + spread()));
    const y = Math.min(2.3, Math.max(-2.6, c[1] + spread()));
    out.push(x, y, 0, x + size * (0.5 + next()), y + size * (0.5 + next()), 1);
  }
  return out;
}

export function mount(root, { Bvh, traceBoxQuery, traceRayQuery }) {
  const build = choice(root, "Build", [["median", "Median"], ["sah", "SAH"], ["morton", "Morton"]], "sah", () => rebuild());
  const top = document.createElement("div");
  root.append(top);
  const canvas = stage(top, "Boxes, the groups of the tree, and a query that you can drag");
  const treeCanvas = stage(top, "The tree from the root down to its leaves");
  treeCanvas.style.height = "9rem";
  treeCanvas.style.marginTop = "0.8rem";
  legend(root, [["s2", "Missed, skipped"], ["s1", "Touched, go inside"], ["s3", "Leaf, test its objects"], ["shape", "Not tested"]]);
  const steps = player(root, { label: "Test", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const query = bar.select("Query", [["box", "Box"], ["ray", "Ray"]], "box", () => ask());
  const amount = bar.slider("Objects", { min: 20, max: 400, step: 20, value: 80 }, () => rebuild());
  const numbers = readouts(root, { tests: "Tests with the tree", all: "Tests without it", found: "Objects found", cost: "Tree cost (SAH)" });

  const view = new View(canvas, { flat: true, fit: [5, 2.9] });
  const chart = new View(treeCanvas, { flat: true, fit: [1, 1] });
  let dirty = true;
  let boxes, tree, nodes, items, ranges, depths, trace, found;
  const target = { center: [-0.6, 0.4, 0], from: [-4.6, -1.6, 0], to: [2.6, 1.3, 0] };

  function rebuild() {
    tree?.free();
    boxes = makeBoxes(amount.value);
    tree = new Bvh(boxes, build.value);
    items = tree.items();
    const flat = tree.nodes();
    nodes = Array.from({ length: flat.length / 9 }, (_, i) => flat.subarray(9 * i, 9 * i + 9));
    ranges = new Array(nodes.length);
    depths = new Array(nodes.length);
    const visit = (i, depth) => {
      depths[i] = depth;
      const [, first, count] = nodes[i].subarray(6);
      if (count > 0) return (ranges[i] = [first, first + count]);
      const left = visit(i + 1, depth + 1);
      const right = visit(nodes[i + 1][6], depth + 1);
      return (ranges[i] = [left[0], right[1]]);
    };
    visit(0, 0);
    ask();
  }

  const half = [0.75, 0.55];
  const corners = () => {
    const [x, y] = target.center;
    return [[x - half[0], y - half[1], 0], [x + half[0], y + half[1], 1]];
  };
  const direction = () => [target.to[0] - target.from[0], target.to[1] - target.from[1], 0];

  function ask() {
    const ray = query.value === "ray";
    trace = ray ? traceRayQuery(tree, [target.from[0], target.from[1], 0.5], direction()) : traceBoxQuery(tree, ...corners());
    const hit = ray ? tree.raycast([target.from[0], target.from[1], 0.5], direction()) : tree.query(...corners());
    found = new Set(ray ? [...hit].slice(0, 1) : hit);
    let objects = 0;
    for (let i = 0; i < trace.length; i += 2) if (trace[i + 1] === LEAF) objects += nodes[trace[i]][8];
    numbers.set({
      tests: trace.length / 2 + objects,
      all: amount.value,
      found: ray ? (found.size ? "first hit" : "none") : found.size,
      cost: digits(tree.cost),
    });
    steps.setMax(trace.length / 2, trace.length / 2);
    dirty = true;
  }

  draggable(view, () =>
    query.value === "ray"
      ? [{ at: target.from, move: (p) => ((target.from = p), ask()) }, { at: target.to, move: (p) => ((target.to = p), ask()) }]
      : [{ at: target.center, reach: 70, move: (p) => ((target.center = p), ask()) }]);

  function draw() {
    const tested = new Map();
    for (let i = 0; i < steps.step; i++) tested.set(trace[2 * i], trace[2 * i + 1]);
    const current = steps.step ? trace[2 * (steps.step - 1)] : -1;
    const opened = new Set();
    for (const [i, outcome] of tested)
      if (outcome === LEAF) for (let k = ranges[i][0]; k < ranges[i][1]; k++) opened.add(items[k]);

    view.clear();
    for (let i = 0; i < amount.value; i++) {
      const [x0, y0, , x1, y1] = boxes.slice(6 * i, 6 * i + 5);
      const quad = [[x0, y0, 0], [x1, y0, 0], [x1, y1, 0], [x0, y1, 0]];
      const hit = opened.has(i) && found.has(i);
      view.polygon(quad, {
        fill: hit ? colors.s3 : opened.has(i) ? fade(colors.s3, 0.35) : fade(colors.shape, 0.75),
        stroke: colors.stage,
      });
    }
    for (const [i, outcome] of tested) {
      const n = nodes[i];
      const color = colors[STATE[outcome].color];
      const quad = [[n[0], n[1], 0], [n[3], n[1], 0], [n[3], n[4], 0], [n[0], n[4], 0]];
      const now = i === current;
      view.polygon(quad, { stroke: now ? color : fade(color, 0.55), width: now ? 4 : 1.5, fill: now ? fade(color, 0.1) : undefined, lift: now ? 2 : 1 });
    }
    if (query.value === "ray") {
      view.line(target.from, target.from.map((c, k) => c + 9 * direction()[k]), colors.ink, 2, { lift: 5 });
      view.dot(target.from, 8, colors.ink, { lift: 6 });
      view.dot(target.to, 8, colors.ink, { lift: 6 });
    } else {
      const [a, b] = corners();
      view.polygon([a, [b[0], a[1], 0], b, [a[0], b[1], 0]].map((p) => [p[0], p[1], 0]), { stroke: colors.ink, width: 2.5, fill: fade(colors.ink, 0.06), lift: 5 });
      view.text(target.center, "drag me", { dx: 0, dy: 4, align: "center" });
    }
    view.flush();

    const c = chart.context;
    chart.clear();
    const rows = Math.max(...depths) + 1;
    const [w, hgt] = [chart.width / items.length, chart.height / rows];
    nodes.forEach((_, i) => {
      const [from, to] = ranges[i];
      const outcome = tested.get(i);
      c.fillStyle = outcome == null ? fade(colors.shape, 0.5) : colors[STATE[outcome].color];
      c.globalAlpha = outcome == null || i === current ? 1 : 0.6;
      c.fillRect(from * w + 0.75, depths[i] * hgt + 0.75, Math.max(1, (to - from) * w - 1.5), hgt - 1.5);
      if (i === current) {
        c.globalAlpha = 1;
        c.strokeStyle = colors.ink;
        c.lineWidth = 2;
        c.strokeRect(from * w + 1, depths[i] * hgt + 1, Math.max(2, (to - from) * w - 2), hgt - 2);
      }
      c.globalAlpha = 1;
    });
    say(steps.step === 0
      ? "Nothing tested yet. The bars below the picture are the tree: the root is on top and spans all objects."
      : STATE[trace[2 * steps.step - 1]].text);
  }

  rebuild();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
