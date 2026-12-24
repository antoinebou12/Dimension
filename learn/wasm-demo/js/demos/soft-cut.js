// Drag across a block of jelly to cut it. Every piece is a soft body of its own.

import { Blade } from "../blade.js";
import { View, colors, mix } from "../view.js";
import { Skin, Solids, solid } from "../solids.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { SOFT_SOLVERS } from "../soft.js";
import { scale, vectors } from "../math.js";

const CELLS = [6, 4, 4];
const SPACING = 0.2;
const DENSITY = 800;
/** Vertices collide as if they were balls of this size. */
const RADIUS = 0.36 * SPACING;
const MOST = 40;
/** Half the size of the stand. It is narrower than the jelly, so what you cut off falls down. */
const STAND = [0.38, 0.2, 0.36];
/** Real jelly has about 5 kPa. That would melt away under its own weight at this size. */
const STIFFNESS = [3e4, 6e4, 1.2e5, 2.5e5];
/** Strokes for the start, from one point to another, as shares of the picture: both ends, then the rest. */
const SHOW = [
  [[0.6, 0.12], [0.6, 0.95]],
  [[0.39, 0.12], [0.39, 0.95]],
  [[0.25, 0.4], [0.8, 0.45]],
];

export function mount(root, { PhysicsWorld, TriMesh }) {
  const solver = choice(root, "Solver", SOFT_SOLVERS.map((s) => [s.id, s.name]), "vbd", (name) => (world.softSolver = name));
  const canvas = stage(root, "A block of jelly that you can cut by dragging across it", "tall");
  const view = new View(canvas, { fit: [1.9, 1.05], target: [0, 0.6, 0], yaw: 0.42, pitch: 0.24 });
  const solids = new Solids(view);
  const blade = new Blade(view, (plane) => cutAlong(plane));
  const box = TriMesh.cuboid(STAND);
  const stand = { mesh: solid(vectors(box.positions), box.indices), place: [0, STAND[1], 0] };
  box.free();
  legend(root, [["s3", "Outside"], ["s2", "Cut faces"]]);
  const say = caption(root);
  const bar = controls(root);
  const drag = bar.select("Drag to", [["cut", "Cut"], ["turn", "Turn the view"]], "cut", (mode) => own(mode === "cut"));
  const stiffness = bar.slider("Stiffness", { min: 0, max: STIFFNESS.length - 1, value: 1, format: (i) => `${digits(STIFFNESS[i] / 1000)} kPa` }, () => restart());
  const push = bar.slider("Push apart", { min: 0, max: 1.5, step: 0.1, value: 0.5, format: (v) => `${v.toFixed(1)} m/s` });
  bar.button("Cut for me", () => {
    const largest = pieces.reduce((a, b) => (a.volume > b.volume ? a : b));
    blade.show = [];
    blade.swingThrough(...ballAround(largest, world.particles()));
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, {
    pieces: "Pieces", volume: "Volume at rest", tetrahedra: "Tetrahedra", cut: "Time of the last cut", step: "Time per step",
  });

  let world = null;
  let pieces = [];
  let whole = 1;
  const watch = new Stopwatch();

  /** Takes the pointer away from the view. On a phone, an upright cut must not scroll the page. */
  function own(cutting) {
    view.busy = blade.active = cutting;
    canvas.style.touchAction = cutting ? "none" : "";
  }
  own(true);

  /** The cuts that run by themselves are only for the first look at the page. */
  function restart(play = false) {
    world?.free();
    world = new PhysicsWorld();
    world.softSolver = solver.value;
    // The balls touch the ground, but the drawn surface goes through their centers.
    world.addGround(-RADIUS);
    world.addBox([0, STAND[1] - RADIUS, 0], STAND, 0);
    world.addSoftBox([0, 2 * STAND[1] + 0.5 * CELLS[1] * SPACING + 0.05, 0], CELLS, SPACING, DENSITY, STIFFNESS[stiffness.value], 0.35);
    world.setSoftDamping(0, 10);
    pieces.forEach((piece) => solids.free(piece.skin));
    pieces = remember([0]);
    whole = pieces[0].volume;
    watch.value = 0;
    blade.demonstrate(play ? SHOW : [], 1.3);
    numbers.set({ cut: "–" });
    say("Drag across the jelly to cut it. A cut goes through everything under your line.");
    count();
  }

  /** What the drawing needs of soft bodies. After a cut, their particles have new numbers. */
  function remember(bodies) {
    const flat = world.particles();
    return bodies.map((body) => {
      const [first, vertices] = world.softRange(body);
      const triangles = world.softSurface(body).map((i) => i - first);
      const skin = new Skin(triangles, world.softCutFaces(body), flat.subarray(3 * first, 3 * (first + vertices)));
      return { body, skin, volume: world.softVolume(body)[1], tetrahedra: world.softTetrahedra(body).length / 4 };
    });
  }

  /** Middle of a piece, and how far it reaches from there. */
  function ballAround({ body }, flat) {
    const [first, vertices] = world.softRange(body);
    const own = flat.subarray(3 * first, 3 * (first + vertices));
    const center = [0, 0, 0];
    own.forEach((x, i) => (center[i % 3] += x / vertices));
    let reach = 0;
    for (let i = 0; i < own.length; i += 3) reach = Math.max(reach, Math.hypot(own[i] - center[0], own[i + 1] - center[1], own[i + 2] - center[2]));
    return [center, reach];
  }

  function count() {
    const sum = (what) => pieces.reduce((total, piece) => total + piece[what], 0);
    numbers.set({ pieces: pieces.length, volume: `${((100 * sum("volume")) / whole).toFixed(2)} %`, tetrahedra: sum("tetrahedra") });
  }

  /** Cuts everything under the line. */
  function cutAlong({ n, d, under }) {
    const start = performance.now();
    const flat = world.particles();
    const hit = pieces.filter((piece) => under(...ballAround(piece, flat)));
    const before = pieces.length;
    let bodies = pieces.length;
    for (const { body } of hit) {
      if (bodies >= MOST) break;
      const made = world.cutSoftBody(body, n, d);
      bodies += made.length - 1;
      if (made.length < 2) continue;
      // Both sides get the same push in opposite directions, so the sum of all motion stays.
      const now = world.particles();
      const parts = [...made].map((i) => {
        const [center] = ballAround({ body: i }, now);
        const side = center[0] * n[0] + center[1] * n[1] + center[2] * n[2] > d;
        return { body: i, side, volume: world.softVolume(i)[1] };
      });
      const share = (side) => parts.reduce((sum, p) => sum + (p.side === side ? p.volume : 0), 0);
      const [ahead, behind] = [share(true), share(false)];
      for (const { body: i, side, volume } of parts) {
        const speed = (push.value * (side ? behind : -ahead)) / (ahead + behind);
        world.pushSoftBody(i, scale(n, speed * volume * DENSITY));
      }
    }
    const done = bodies - before;
    if (done) {
      numbers.set({ cut: `${digits(performance.now() - start, 2)} ms` });
      pieces.forEach((piece) => solids.free(piece.skin));
      pieces = remember(Array.from({ length: bodies }, (_, i) => i));
      count();
    }
    if (bodies >= MOST) say(`That makes ${bodies} pieces, which is enough for this demo. Press “Start again” for a new block.`);
    else if (done) say(`${done === 1 ? "One new piece" : `${done} new pieces`}. Each one keeps the shape and the stress it had, and is a soft body of its own.`);
    else say(hit.length ? "This line would only take off a crumb, so the piece stays whole." : "Nothing under this line to cut. Drag across the jelly.");
  }

  restart(true);
  return {
    frame(dt) {
      blade.tick(dt);
      const before = watch.value;
      const start = performance.now();
      const steps = world.advance(dt);
      if (steps) {
        const each = (performance.now() - start) / steps;
        watch.value = before + (each - before) * (before ? 0.05 : 1);
      }

      view.clear();
      view.floor(3, 0.5);
      const flat = world.particles();
      const items = pieces.map(({ body, skin }) => {
        const [first, vertices] = world.softRange(body);
        skin.move(flat.subarray(3 * first, 3 * (first + vertices)));
        return { mesh: skin, color: mix(colors.s3, colors.stage, 0.09 * (body % 4)), core: mix(colors.s2, colors.stage, 0.09 * (body % 4)) };
      });
      solids.draw([{ ...stand, color: colors.shape }, ...items], { shadows: true });
      view.flush();
      blade.draw();
      numbers.set({ step: `${digits(watch.value, 2)} ms` });
    },
  };
}
