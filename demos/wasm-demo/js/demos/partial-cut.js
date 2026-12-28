// A slab of jelly between two clamps. The knife goes only as deep as you like, so a cut can gape.

import { Blade } from "../blade.js";
import { View, colors, fade, mix } from "../view.js";
import { Skin, Solids, solid } from "../solids.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { SOFT_SOLVERS } from "../soft.js";
import { clamp, cross, dot, mulAdd, normalize, scale, sub, vectors } from "../math.js";

const CELLS = [8, 3, 4];
const SPACING = 0.2;
const HALF = CELLS.map((n) => 0.5 * n * SPACING);
const DENSITY = 800;
const STIFFNESS = 8e4;
/** Vertices collide as if they were balls of this size. */
const RADIUS = 0.36 * SPACING;
const MOST = 30;
/** More tetrahedra than this would make the demo stutter. */
const FULL = 2600;
/** Strokes for the start: both ends on top of the slab, and how deep the knife goes. */
const SHOW = [
  [[-0.2, -0.6], [-0.25, 0.6]],
  [[0.3, -0.18], [0.38, 0.2]],
];

export function mount(root, { PhysicsWorld, TriMesh }) {
  const solver = choice(root, "Solver", SOFT_SOLVERS.map((s) => [s.id, s.name]), "vbd", (name) => (world.softSolver = name));
  const canvas = stage(root, "A slab of jelly between two clamps that you can cut by dragging across it", "tall");
  const view = new View(canvas, { fit: [1.3, 0.8], target: [0, 0.2, 0], yaw: 0.32, pitch: 0.62 });
  const solids = new Solids(view);
  const blade = new Blade(view, ({ rays }) => cutAlong(rays));
  const cuboid = (half) => {
    const box = TriMesh.cuboid(half);
    const look = solid(vectors(box.positions), box.indices);
    box.free();
    return look;
  };
  const board = { mesh: cuboid([1.2, 0.05, 0.62]), place: [0, -0.05, 0] };
  const jaw = cuboid([0.05, HALF[1] + 0.05, HALF[2] + 0.07]);
  legend(root, [["s3", "Outside"], ["s2", "Cut faces"], ["shape", "Clamps"]]);
  const say = caption(root);
  const bar = controls(root);
  const drag = bar.select("Drag to", [["cut", "Cut"], ["turn", "Turn the view"]], "cut", (mode) => own(mode === "cut"));
  const depth = bar.slider("Depth of the knife", { min: 0.2, max: 1.1, step: 0.1, value: 0.6, format: (v) => (v > 1 ? "all the way" : `${Math.round(100 * v)} %`) });
  const pull = bar.slider("Stretch", { min: 0, max: 0.24, step: 0.02, value: 0.1, format: (v) => `${Math.round(100 * v)} %` });
  bar.button("Cut for me", () => {
    const random = (size) => size * (2 * Math.random() - 1);
    const [x, z, turn] = [random(0.45), random(0.15), Math.PI * Math.random()];
    const [dx, dz] = [0.35 * Math.cos(turn), 0.35 * Math.sin(turn)];
    blade.show = [];
    blade.swing(...[-1, 1].map((s) => pixel([x + s * dx, z + s * dz])));
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, {
    pieces: "Pieces", wounds: "Cuts that end inside", tetrahedra: "Tetrahedra", cut: "Time of the last cut", step: "Time per step",
  });

  let world = null;
  let pieces = [];
  let stretch = 0; // how far each clamp is from where it started
  const watch = new Stopwatch();

  function own(cutting) {
    view.busy = blade.active = cutting;
    canvas.style.touchAction = cutting ? "none" : "";
  }
  own(true);

  /** Where a point on top of the slab is on the screen. */
  const pixel = ([x, z]) => view.project([x, 2 * HALF[1], z]).slice(0, 2);

  function restart(play = false) {
    world?.free();
    world = new PhysicsWorld();
    world.softSolver = solver.value;
    // The balls touch the board, but the drawn surface goes through their centers.
    world.addBox([0, -0.5 - RADIUS, 0], [3, 0.5, 3], 0);
    world.addSoftBox([0, HALF[1], 0], CELLS, SPACING, DENSITY, STIFFNESS, 0.35);
    world.setSoftDamping(0, 14);
    stretch = 0;
    show([0]);
    watch.value = 0;
    const lines = SHOW.map((line) => line.map(pixel).map(([x, y]) => [x / view.width, y / view.height]));
    blade.demonstrate(play ? lines : [], 1.2);
    numbers.set({ cut: "–" });
    say("Drag across the top to cut. The knife is upright and only goes as deep as you set it.");
  }

  /** Remembers what the drawing needs. After a cut, all particles have new numbers. */
  function show(bodies) {
    pieces.forEach((piece) => solids.free(piece.skin));
    const flat = world.particles();
    pieces = bodies.map((body) => {
      const [first, vertices] = world.softRange(body);
      const triangles = world.softSurface(body).map((i) => i - first);
      const skin = new Skin(triangles, world.softCutFaces(body), flat.subarray(3 * first, 3 * (first + vertices)));
      return { body, skin, wounds: world.softWounds(body), tetrahedra: world.softTetrahedra(body).length / 4 };
    });
    const sum = (what) => pieces.reduce((total, piece) => total + piece[what], 0);
    numbers.set({ pieces: pieces.length, wounds: sum("wounds"), tetrahedra: sum("tetrahedra") });
  }

  /** Both ends of the knife's edge on top of the slab. Null if you look from below. */
  function onTop(rays) {
    const ends = rays.map(({ origin, direction }) => {
      const t = (2 * HALF[1] - origin[1]) / direction[1];
      return t > 0 && direction[1] < 0 ? mulAdd(origin, direction, t) : null;
    });
    return ends[0] && ends[1] ? ends : null;
  }

  const deep = () => 2 * HALF[1] * depth.value;

  function cutAlong(rays) {
    const line = onTop(rays);
    if (!line) return say("Turn the view so that you look at the slab from above.");
    if (pieces.reduce((sum, p) => sum + p.tetrahedra, 0) > FULL || pieces.length >= MOST) {
      return say("That is enough for this demo. Press “Start again” for a new slab.");
    }
    const [from, to] = line;
    const along = normalize(sub(to, from));
    const n = cross(along, [0, 1, 0]);
    // The knife ends at both ends of your line and at its tip.
    const back = scale(along, -1);
    const ends = [...along, dot(along, to), ...back, dot(back, from), 0, -1, 0, deep() - 2 * HALF[1]];
    const start = performance.now();
    const count = () => pieces.map(({ body }) => world.softRange(body)[1]).join();
    const before = count();
    const bodies = new Set(pieces.flatMap(({ body }) => [...world.cutSoftBodyWith(body, n, dot(n, from), ends)]));
    const spent = performance.now() - start;
    if (count() === before) return say("Nothing to cut there. Drag across the top of the slab.");
    const more = bodies.size - pieces.length;
    numbers.set({ cut: `${digits(spent, 2)} ms` });
    show([...bodies]);
    if (more) say(`Now the cut has reached around: ${more === 1 ? "one new piece" : `${more} new pieces`}.`);
    else say(pull.value ? "Still one piece. The slab is stretched, so the cut gapes, and widest where it is deepest." : "Still one piece. Without any stretch, the two sides just lie on each other.");
  }

  /** Moves the clamps toward where the slider wants them. */
  function moveClamps(dt) {
    const shift = clamp(pull.value * HALF[0] - stretch, -0.4 * dt, 0.4 * dt);
    // The next layer of vertices is a whole cell away from the clamp.
    const grip = HALF[0] + stretch - 0.4 * SPACING;
    for (const { body } of pieces) for (const side of [-1, 1]) world.holdSoftBody(body, [side, 0, 0], grip, [side * shift, 0, 0]);
    stretch += shift;
  }

  restart(true);
  return {
    frame(dt) {
      blade.tick(dt);
      moveClamps(dt);
      const before = watch.value;
      const start = performance.now();
      const steps = world.advance(dt);
      if (steps) {
        const each = (performance.now() - start) / steps;
        watch.value = before + (each - before) * (before ? 0.05 : 1);
      }

      view.clear();
      const flat = world.particles();
      const items = pieces.map(({ body, skin }) => {
        const [first, vertices] = world.softRange(body);
        skin.move(flat.subarray(3 * first, 3 * (first + vertices)));
        return { mesh: skin, color: mix(colors.s3, colors.stage, 0.09 * (body % 4)), core: mix(colors.s2, colors.stage, 0.09 * (body % 4)) };
      });
      const jaws = [-1, 1].map((side) => ({ mesh: jaw, place: [side * (HALF[0] + stretch + 0.05), HALF[1], 0], color: colors.shape }));
      solids.draw([{ ...board, color: mix(colors.shape, colors.stage, 0.6) }, ...jaws, ...items]);
      const line = blade.stroke && onTop(blade.rays(blade.stroke.from, blade.stroke.to));
      if (line) {
        const tip = line.map((p) => [p[0], p[1] - deep(), p[2]]);
        view.polygon([line[0], line[1], tip[1], tip[0]], { fill: fade(colors.ink, 0.2), stroke: colors.ink, width: 1.5 });
      }
      view.flush();
      blade.draw();
      numbers.set({ step: `${digits(watch.value, 2)} ms` });
    },
  };
}
