// A coarse shape with corners to drag, and the smooth surface that comes from it.

import { mover, draggableByTouch } from "../mover.js";
import { clamp } from "../math.js";
import { Surface, clickable, plain } from "../surface.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

const SHAPES = [["l", "The letter L"], ["t", "The letter T"], ["frame", "A frame with a hole"], ["cube", "A cube"], ["tetrahedron", "A tetrahedron"], ["box", "A box without a lid"]];
const MOST_ROUNDS = 4;
/** Seconds between the rounds of the first picture. */
const PAUSE = 0.9;
/** The sharpness slider goes in quarters up to three rounds, and one step farther to infinity. */
const FOREVER = 13;
const sharpnessOf = (v) => (v === FOREVER ? Infinity : v / 4);
/** Corners stay this close to the middle. */
const REACH = 1.7;

export function mount(root, { SubdivisionCage }) {
  const canvas = stage(root, "A smooth surface inside of a coarse shape in 3D, with dots on the corners", "tall");
  const view = new View(canvas, { fit: [1.75, 1.32], yaw: 0.55, pitch: 0.32 });
  const surface = new Surface(view);
  legend(root, [["ink", "Coarse shape"], ["s2", "Sharp edges"], ["s3", "Where the marked corner ends"]]);
  const say = caption(root);

  const row = controls(root);
  const shape = row.select("Coarse shape", SHAPES, "l", () => load());
  const rounds = row.slider("Rounds", { min: 0, max: MOST_ROUNDS, value: 0 }, () => {
    growing = false;
    stale = true;
  });
  const marks = row.select("Sharp edges", [["none", "None"], ["outline", "Some"], ["all", "All"], ["own", "The ones that I click"]], "none", () => {
    if (sharpness.value === 0) sharpness.value = 6;
    mark();
  });
  const sharpness = row.slider("Sharp for", { min: 0, max: FOREVER, value: 6, format: (v) => (v === FOREVER ? "ever" : `${v / 4} ${v === 4 ? "round" : "rounds"}`) }, () => mark());
  const cage = row.toggle("Show the coarse shape", true, () => (view.dirty = true));
  const wire = row.toggle("Lines of the faces", true, () => (stale = true));
  row.button("Start again", () => load());
  const out = readouts(root, { points: "Points", faces: "Faces", special: "Special points", euler: "Points − edges + faces" });
  const panel = mover(root, {
    title: "Move a corner with sliders", name: "Corner", axes: ["Left to right", "Down to up", "Back to front"], low: -REACH, high: REACH,
    count: () => points.length,
    get: (i) => points[i],
    move: (i, place) => move(i, place),
    onPick: (i) => {
      chosen = i;
      view.dirty = true;
    },
  });

  let mesh = null;
  let points = [];
  let directions = [];
  let edges = [];
  /** Numbers of the sharp edges. */
  let sharp = new Set();
  let chosen = 0;
  let growing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let wait = 0;
  let counts = [];
  /** Whether the fine surface has to be computed again. That happens at most once per frame. */
  let stale = true;

  const vectors = (flat) => Array.from({ length: flat.length / 3 }, (_, i) => [...flat.slice(3 * i, 3 * i + 3)]);

  function load() {
    mesh?.free();
    mesh = new SubdivisionCage(shape.value);
    points = vectors(mesh.points());
    const flat = mesh.edges();
    edges = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);
    // The corner that is highest and closest to the reader.
    const height = ([x, y, z]) => 0.5 * x + 2 * y + z;
    chosen = points.reduce((best, p, i) => (height(p) > height(points[best]) ? i : best), 0);
    if (marks.value === "own") marks.value = "none";
    mark();
    panel.update(chosen);
  }

  function mark() {
    if (marks.value === "none") sharp = new Set();
    if (marks.value === "outline" || marks.value === "all") sharp = new Set(mesh.bends(marks.value === "all"));
    edges.forEach((_, i) => mesh.sharpen(i, sharp.has(i) ? sharpnessOf(sharpness.value) : 0));
    stale = true;
  }

  function move(i, place) {
    points[i] = place.map((v) => clamp(v, -REACH, REACH));
    mesh.movePoint(i, ...points[i]);
    chosen = i;
    stale = true;
  }

  function refine() {
    stale = false;
    mesh.refine(rounds.value);
    counts = mesh.counts();
    directions = vectors(mesh.directions());
    const positions = mesh.positions();
    const count = positions.length / 3;
    const skin = { positions, normals: mesh.normals(), triangles: mesh.triangles(), count };
    // The parts of the surface have one color, so the numbers behind the colors are all zero.
    Object.assign(surface, { skin, values: new Float32Array(count), wire: wire.checked ? mesh.strips() : new Float32Array(0), changed: true });
    view.dirty = true;
  }

  /** The visible edge under the pointer, or −1. */
  function edgeAt(event) {
    const box = canvas.getBoundingClientRect();
    const [x, y] = [event.clientX - box.left, event.clientY - box.top];
    let best = { edge: -1, depth: -Infinity };
    edges.forEach(([a, b], edge) => {
      const [p, q] = [view.project(points[a]), view.project(points[b])];
      const [dx, dy] = [q[0] - p[0], q[1] - p[1]];
      const t = clamp(((x - p[0]) * dx + (y - p[1]) * dy) / (dx * dx + dy * dy || 1), 0, 1);
      const depth = p[2] + t * (q[2] - p[2]);
      if (Math.hypot(p[0] + t * dx - x, p[1] + t * dy - y) < 12 && depth > best.depth) best = { edge, depth };
    });
    return best.edge;
  }

  function draw() {
    view.clear();
    const ways = cage.checked
      ? edges.map(([a, b], i) => ({ points: [points[a], points[b]], color: sharp.has(i) && sharpness.value ? colors.s2 : colors["ink-2"], width: sharp.has(i) && sharpness.value ? 3.5 : 1.6 }))
      : [];
    surface.draw({ palette: plain(mix(colors.s1, colors.shape, 0.55)), wire: wire.checked, ways });
    if (cage.checked) {
      points.forEach((p, i) => {
        // Corners that point away from the reader are pale.
        const front = view.toView(directions[i])[2] > -0.2;
        if (i !== chosen) view.dot(p, front ? 5 : 3.5, front ? colors.ink : fade(colors.ink, 0.35), { lift: front ? 10 : 0, ring: front });
      });
      const end = [...mesh.limit(chosen)];
      view.line(points[chosen], end, colors.s3, 2, { dash: [3, 4], lift: 20 });
      view.dot(end, 5, colors.s3, { lift: 21 });
      view.dot(points[chosen], 7.5, colors.ink, { lift: 22 });
    }
    view.flush();
    const [corners, lines, faces, special] = counts;
    out.set({ points: corners, faces, special, euler: corners - lines + faces });
    const others = special === 1 ? "At one point, the number of edges is not four." : `At ${special} points inside, the number of edges is not four.`;
    const n = rounds.value;
    say(n === 0
      ? "This is the coarse shape. Drag its corners, or start with the first round."
      : `${n === 1 ? "After one round" : `After ${n} rounds`}, there are ${faces} faces with four corners. ${special ? `${others} The rounds that follow add no more of them.` : "Four edges meet at every point inside."}`);
  }

  draggableByTouch(view, () => (cage.checked ? points.map((at, i) => ({
    at,
    reach: 20,
    move: (to) => {
      move(i, to);
      panel.update(i);
    },
  })) : []));
  clickable(view, (event) => {
    const edge = cage.checked ? edgeAt(event) : -1;
    if (edge < 0) return;
    if (!sharp.delete(edge)) sharp.add(edge);
    marks.value = "own";
    if (sharpness.value === 0) sharpness.value = 6;
    mark();
  });
  if (!growing) rounds.value = MOST_ROUNDS;
  load();

  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      wait += dt;
      if (growing && wait > PAUSE) {
        wait = 0;
        rounds.value += 1;
        growing = rounds.value < MOST_ROUNDS;
        stale = true;
      }
      if (stale) refine();
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
