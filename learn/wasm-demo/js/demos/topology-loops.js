// How a computer finds the loops around holes: two trees that do not cross, and what is left.

import { View, colors, mix } from "../view.js";
import { Surface, clickable, picker, plain, skin } from "../surface.js";
import { caption, choice, legend, player, readouts, stage } from "../ui.js";
import { count, split } from "../mesh.js";
import { vectors } from "../math.js";

/** Steps in which each tree grows. */
const GROW = 8;
const LOOPS = ["s3", "s1", "s2", "ink", "s3", "s1"];

export function mount(root, { SurfaceTrees, topologyShape, pickSurface }) {
  const shape = choice(root, "Shape", [["ball", "Ball"], ["ring", "Ring"], ["mug", "Mug"], ["two", "Two rings"], ["three", "Three rings"]], "ring", () => load());
  const { left, right } = split(root);
  const view = new View(stage(left, "Trees and loops on a shape made of triangles"), { fit: [1.35, 1.1], yaw: 0.4, pitch: 0.4 });
  const surface = new Surface(view);
  const pick = picker(view, pickSurface);
  legend(left, [["s1", "First tree"], ["s2", "Second tree"], ["s3", "Left over"]]);
  const steps = player(right, { label: "Step", interval: 0.45, onChange: () => tell() });
  const say = caption(right);
  const out = readouts(right, { edges: "Edges", tree: "In the first tree", cotree: "In the second tree", left: "Left over", loops: "Loops" });

  let mesh = null;
  let flat = null;
  let tree = [];
  let cotree = [];
  let rest = [];
  let loops = [];
  let start = [0, 0, 0];

  const pairs = (numbers) => {
    const points = vectors(numbers);
    return Array.from({ length: points.length / 2 }, (_, i) => [points[2 * i], points[2 * i + 1]]);
  };

  function load() {
    mesh?.free();
    mesh = topologyShape(shape.value, shape.value === "ball" ? 2 : 1);
    flat = skin(mesh);
    surface.setSkin(flat);
    // The corner that is closest to the reader.
    const points = vectors(flat.positions);
    const depth = points.map((p) => view.toView(p)[2]);
    grow(depth.indexOf(Math.max(...depth)));
    steps.setMax(2 * GROW + 1 + loops.length, 0);
  }

  function grow(corner) {
    const trees = new SurfaceTrees(mesh, corner);
    start = vectors(flat.positions)[corner];
    tree = pairs(trees.tree());
    const links = vectors(trees.cotree());
    cotree = Array.from({ length: links.length / 3 }, (_, i) => [[links[3 * i], links[3 * i + 1]], [links[3 * i + 1], links[3 * i + 2]]]);
    rest = pairs(trees.left());
    loops = Array.from({ length: trees.loops() }, (_, i) => vectors(trees.loopPoints(i)));
    trees.free();
    tell();
  }

  function tell() {
    const { step } = steps;
    const grown = (all, first) => all.slice(0, Math.round((all.length * Math.min(GROW, Math.max(0, step - first))) / GROW));
    out.set({ edges: count(tree.length + cotree.length + rest.length), tree: grown(tree, 0).length, cotree: grown(cotree, GROW).length, left: step > 2 * GROW ? rest.length : 0, loops: Math.max(0, step - 2 * GROW - 1) });
    const which = step - 2 * GROW - 2;
    say(step === 0 ? "The black dot is the start. Click the shape to start somewhere else."
      : step <= GROW ? "The first tree walks along edges from the start and takes the shortest way to each vertex. It never closes a loop."
        : step <= 2 * GROW ? "The second tree walks from triangle to triangle, but never across an edge of the first tree. It also never closes a loop."
          : step === 2 * GROW + 1 ? (rest.length ? `Now ${rest.length} edges are in no tree, two for each hole. This is no accident.` : "Every edge is in one of the two trees. This only happens on a ball, and on all shapes that are balls for topology.")
            : `Loop ${which + 1}: from both ends of a left over edge back to the start, along the first tree. It cannot shrink to a point.`);
    view.dirty = true;
  }

  clickable(view, (event) => {
    const found = pick.under(mesh, event);
    if (!found) return;
    const [triangle, ...weights] = found.at;
    const nearest = [0, 1, 2].reduce((a, b) => (weights[b] > weights[a] ? b : a));
    grow(flat.triangles[3 * triangle + nearest]);
    steps.setMax(2 * GROW + 1 + loops.length);
  });

  function draw() {
    const { step } = steps;
    const part = (first) => Math.min(1, Math.max(0, (step - first) / GROW));
    const which = step - 2 * GROW - 2;
    const calm = which >= 0;
    const pale = (color) => (calm ? mix(color, colors.shape, 0.65) : color);
    const ways = [
      { pieces: tree.slice(0, Math.round(tree.length * part(0))), color: pale(colors.s1), width: calm ? 1.5 : 3, hidden: false },
      { pieces: cotree.slice(0, Math.round(cotree.length * part(GROW))).flat(), color: pale(colors.s2), width: calm ? 1.2 : 2.2, hidden: false },
    ];
    if (step > 2 * GROW) ways.push({ pieces: rest, color: colors.s3, width: calm ? 4 : 6 });
    for (let i = 0; i <= which; i++) {
      ways.push({ points: [...loops[i], loops[i][0]], color: colors[LOOPS[i % LOOPS.length]], width: i === which ? 6 : 3.5 });
    }
    view.clear();
    surface.draw({ palette: plain(mix(colors.shape, colors.stage, 0.35)), wire: true, ways: [...ways, { pieces: [[start, start]], color: colors.ink, width: 11 }] });
    view.flush();
  }

  load();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
