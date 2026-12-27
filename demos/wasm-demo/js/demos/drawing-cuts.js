// How one edge is cut into visible and hidden pieces, face by face.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { PARTS, aim, corners, drawSolid, stroke } from "../solid.js";
import { caption, choice, controls, digits, h, player, readouts, stage } from "../ui.js";

// From these sides (yaw and pitch), an edge is partly hidden.
const SIDES = { bracket: [-1.5, 0.35], steps: [-1.2, 0.45], wedge: [-2.25, 0.45] };

export function mount(root, { DrawingPart }) {
  const kind = choice(root, "Part", PARTS, "bracket", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "The part, with one edge in color and the face that is compared with it. Drag to turn it", "grab"));
  const chart = new View(stage(right, "The hidden stretches of the edge, one row for each face, and all of them together", "low"), { flat: true });
  const numbers = readouts(right, { length: "Length of the edge", visible: "Visible", faces: "Faces that hide something" });
  const steps = player(root, { label: "Step", interval: 1.4, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const edge = bar.slider("Edge", { min: 1, max: 2, value: 1 }, () => change());

  let part = null;
  let points = [];
  let edges = []; // the ones that belong into the picture: ends and number
  let cuts = []; // faces that hide something: number and stretches
  let all = []; // the union of their stretches
  let dirty = true;

  /** The number of faces that hide something, and all hidden stretches of an edge. */
  function compare(number) {
    const flat = part.cuts(view.yaw, view.pitch, number);
    const rows = [];
    for (let i = 0; i < flat.length;) {
      const [face, count] = flat.subarray(i, i + 2);
      const stretches = Array.from({ length: count }, (_, k) => [...flat.subarray(i + 2 + 2 * k, i + 4 + 2 * k)]);
      rows.push({ face, stretches });
      i += 2 + 2 * count;
    }
    const union = rows.pop().stretches;
    return { cuts: rows.filter((row) => row.stretches.length), all: union };
  }

  function findEdges() {
    const flat = part.edges(view.yaw, view.pitch);
    edges = [];
    for (let i = 0; i < flat.length; i += 3) if (flat[i + 2]) edges.push({ number: i / 3, ends: [flat[i], flat[i + 1]] });
    edge.input.max = edges.length;
  }

  function load() {
    part?.free();
    part = new DrawingPart(kind.value);
    [view.yaw, view.pitch] = SIDES[kind.value];
    points = aim(view, part);
    findEdges();
    // Start with an edge that several faces hide in part.
    const score = edges.map(({ number }) => {
      const found = compare(number);
      const hidden = found.all.reduce((sum, [a, b]) => sum + b - a, 0);
      return hidden > 0.1 && hidden < 0.9 ? found.cuts.length + found.all.length : 0;
    });
    edge.value = score.indexOf(Math.max(...score)) + 1;
    change();
  }

  function change() {
    ({ cuts, all } = compare(edges[edge.value - 1].number));
    steps.setMax(cuts.length + 1, cuts.length + 1);
    dirty = true;
  }

  const percent = (v) => `${Math.round(100 * v)}%`;

  function draw() {
    const { ends } = edges[edge.value - 1];
    const step = steps.step;
    const done = step > cuts.length;
    const now = done || step === 0 ? null : cuts[step - 1];
    view.clear();
    drawSolid(view, part, { chosen: now?.face ?? -1 });
    const places = corners(view, part);
    const [p, q] = ends.map((i) => places[i]);
    const at = (t) => [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
    const c = view.context;
    // First the whole edge, and then everything that is hidden so far.
    stroke(c, p, q, colors.s3, 5);
    for (const { stretches } of cuts.slice(0, done ? cuts.length : step)) {
      for (const [a, b] of stretches) {
        stroke(c, at(a), at(b), colors.stage, 6);
        stroke(c, at(a), at(b), colors.s2, 4, true);
      }
    }
    for (const [x, y] of [p, q]) {
      c.beginPath();
      c.arc(x, y, 5, 0, 7);
      c.fillStyle = colors.ink;
      c.fill();
    }

    chart.clear();
    const rows = Math.max(4, cuts.length + 1);
    const plot = new Plot(chart, { x: [0, 1], y: [rows + 0.2, -0.2], box: [70, 12, -16, -34] });
    plot.axes({ xs: [0, 0.25, 0.5, 0.75, 1], ys: [], formatX: percent, x: "Position on the edge" });
    const row = (k, name, stretches, base, over) => {
      const tall = 0.34;
      plot.bar(0, 1, k + 0.5 + tall, k + 0.5 - tall, base);
      for (const [a, b] of stretches) plot.bar(a, b, k + 0.5 + tall, k + 0.5 - tall, over);
      plot.label(8, plot.py(k + 0.5) + 4, name, { size: 12, color: colors["ink-2"] });
    };
    cuts.forEach(({ stretches }, k) => k < step && row(k, `Face ${k + 1}`, stretches, fade(colors.muted, 0.12), k === step - 1 ? colors.s1 : fade(colors.s1, 0.45)));
    if (done) row(cuts.length, "Result", all, colors.s3, colors.s2);

    const long = Math.hypot(...points[ends[0]].map((v, k) => v - points[ends[1]][k]));
    const hidden = all.reduce((sum, [a, b]) => sum + b - a, 0);
    numbers.set({ length: `${digits(long)} mm`, visible: done ? percent(1 - hidden) : "?", faces: cuts.length });
    if (step === 0) say("The green edge could be visible from one end to the other. Compare it with each face that looks at you.");
    else if (now) {
      const places = now.stretches.map(([a, b]) => `${percent(a)} to ${percent(b)}`).join(" and from ");
      say(`This face lies in front of the edge from ${places} of its length.`);
    } else if (!cuts.length) say("No face lies in front of this edge, so all of it is a solid line.");
    else say("Everything that a face hides becomes a dashed line. The rest is a solid line.");
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) {
        // From another side, other faces lie in front.
        const { number } = edges[edge.value - 1];
        findEdges();
        const same = edges.findIndex((e) => e.number === number);
        edge.value = Math.max(0, same) + 1;
        const before = cuts.length;
        ({ cuts, all } = compare(edges[edge.value - 1].number));
        if (cuts.length !== before) steps.setMax(cuts.length + 1, cuts.length + 1);
      }
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
