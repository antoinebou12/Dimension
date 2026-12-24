// Drag across a solid to cut it. Every piece becomes a body of its own.

import { Blade } from "../blade.js";
import { View, colors, mix } from "../view.js";
import { Solids, solid } from "../solids.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { dot, length, mulAdd, rotate, scale, sub, vectors } from "../math.js";

const DENSITY = 400;
const MOST = 90;
/** Smaller parts than this share of the whole are dust and leave the scene. */
const DUST = 2e-6;
/** Strokes for the start, from one point to another, as shares of the picture. */
const SHOW = [
  [[0.3, 0.1], [0.62, 0.95]],
  [[0.12, 0.62], [0.9, 0.48]],
  [[0.72, 0.12], [0.42, 0.96]],
  [[0.1, 0.4], [0.88, 0.8]],
];

export function mount(root, { PhysicsWorld, TriMesh, duck }) {
  const SHAPES = {
    duck: () => duck(22),
    block: () => TriMesh.cuboid([0.85, 0.85, 0.85]),
    ring: () => TriMesh.ring(0.95, 0.34, 48, 20).turned([Math.SQRT1_2, Math.SQRT1_2, 0, 0]),
  };
  const solver = choice(root, "Solver", [["avbd", "AVBD"], ["soft-step", "Soft step"], ["xpbd", "XPBD"]], "avbd", (name) => (world.solver = name));
  const canvas = stage(root, "A solid that you can cut by dragging across it", "tall");
  const view = new View(canvas, { fit: [2.6, 1.55], target: [0, 0.85, 0], yaw: 0.5, pitch: 0.24 });
  const solids = new Solids(view);
  const blade = new Blade(view, (plane) => cutAlong(plane));
  legend(root, [["s1", "Outside"], ["s2", "Cut faces"]]);
  const say = caption(root);
  const bar = controls(root);
  const shape = bar.select("Shape", [["duck", "Duck"], ["block", "Block"], ["ring", "Ring"]], "duck", () => restart());
  const drag = bar.select("Drag to", [["cut", "Cut"], ["grab", "Grab a piece"], ["turn", "Turn the view"]], "cut", (mode) => {
    own(mode !== "turn");
    blade.active = mode === "cut";
  });
  const push = bar.slider("Push apart", { min: 0, max: 2, step: 0.1, value: 0.5, format: (v) => `${v.toFixed(1)} m/s` });
  const hulls = bar.toggle("Show what collides", false);
  bar.button("Cut for me", () => {
    const largest = pieces.reduce((a, b) => (a.volume > b.volume ? a : b));
    blade.show = [];
    blade.swingThrough(pose(largest.body).place, largest.reach);
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, {
    pieces: "Pieces", volume: "Volume that is left", open: "Open edges", cut: "Time of the last cut", step: "Time per step",
  });

  let world = null;
  let pieces = [];
  let whole = 1;
  let grabbed = null;
  const watch = new Stopwatch();

  /** Takes the pointer away from the view. On a phone, an upright cut must not scroll the page. */
  function own(pointer) {
    view.busy = pointer;
    canvas.style.touchAction = pointer ? "none" : "";
  }
  own(true);

  /** The cuts that run by themselves are only for the first look at the page. */
  function restart(play = false) {
    for (const piece of pieces) forget(piece);
    world?.free();
    world = new PhysicsWorld();
    world.solver = solver.value;
    world.addGround(0);
    const made = SHAPES[shape.value]();
    const low = made.positions.reduce((least, v, i) => (i % 3 === 1 ? Math.min(least, v) : least), Infinity);
    const mesh = made.moved([0, 0.001 - low, 0]);
    made.free();
    whole = mesh.volume;
    const body = world.addMesh(mesh.positions, mesh.indices, DENSITY);
    const { place } = pose(body);
    pieces = [remember(body, mesh.moved(scale(place, -1)), [])];
    mesh.free();
    [grabbed, watch.value] = [null, 0];
    blade.demonstrate(play ? SHOW : [], 0.7);
    numbers.set({ cut: "–" });
    say("Drag across the shape to cut it. A cut goes through everything under your line.");
    count();
  }

  function pose(body) {
    const t = world.transforms().subarray(7 * body, 7 * body + 7);
    return { place: [...t.subarray(0, 3)], turn: [...t.subarray(3)] };
  }

  /** Everything about a piece. The mesh and the planes of its cuts are relative to its body. */
  function remember(body, mesh, planes) {
    const points = vectors(mesh.positions);
    const onPlane = (t) => planes.some(([n, d]) => t.every((p) => Math.abs(dot(n, p) - d) < 2e-4));
    return {
      body, mesh, planes,
      volume: mesh.volume,
      open: mesh.openEdges,
      reach: Math.max(...points.map(length)),
      look: solid(points, mesh.indices, onPlane),
      hull: null,
    };
  }

  function forget(piece) {
    solids.free(piece.look);
    piece.mesh.free();
  }

  function count() {
    numbers.set({
      pieces: pieces.length,
      volume: `${((100 * pieces.reduce((sum, p) => sum + p.volume, 0)) / whole).toFixed(2)} %`,
      open: pieces.reduce((sum, p) => sum + p.open, 0),
    });
  }

  /** Cuts one piece along the plane n · x = d. Returns the new pieces, or null if it stays whole. */
  function divide(piece, n, d) {
    const { place, turn } = pose(piece.body);
    const back = [turn[0], -turn[1], -turn[2], -turn[3]];
    const [normal, offset] = [rotate(back, n), d - dot(n, place)];
    const parts = [];
    piece.mesh.splitByPlane(normal, offset).forEach((side, i) => {
      for (const mesh of side.looseParts()) {
        if (mesh.volume > DUST * whole) parts.push({ mesh, volume: mesh.volume, front: i === 0 });
        else mesh.free();
      }
      side.free();
    });
    if (!parts.some((p) => p.front) || parts.every((p) => p.front)) {
      parts.forEach((p) => p.mesh.free());
      return null;
    }
    // The largest part takes over the body, after all others were cut out of it.
    parts.sort((a, b) => a.volume - b.volume);
    const share = (front) => parts.reduce((sum, p) => sum + (p.front === front ? p.volume : 0), 0);
    const [ahead, behind] = [share(true), share(false)];
    const made = [];
    parts.forEach((part, i) => {
      const data = [part.mesh.positions, part.mesh.indices, DENSITY];
      let { body } = piece;
      if (i < parts.length - 1) body = world.addPiece(piece.body, ...data);
      else world.becomePiece(body, ...data);
      const now = pose(body);
      const center = rotate(back, sub(now.place, place));
      const mesh = part.mesh.moved(scale(center, -1));
      part.mesh.free();
      const planes = [...piece.planes, [normal, offset]].map(([m, e]) => [m, e - dot(m, center)]);
      made.push(remember(body, mesh, planes));
      // Both sides get the same push in opposite directions, so the sum of all motion stays.
      const speed = (push.value * (part.front ? behind : -ahead)) / (ahead + behind);
      world.applyImpulse(body, scale(n, speed * part.volume * DENSITY), now.place);
    });
    forget(piece);
    return made;
  }

  /** Cuts everything under the line. */
  function cutAlong({ n, d, under }) {
    const start = performance.now();
    let [done, failed] = [0, 0];
    pieces = pieces.flatMap((piece) => {
      if (pieces.length + done >= MOST || !under(pose(piece.body).place, piece.reach)) return [piece];
      try {
        const made = divide(piece, n, d);
        done += made ? made.length - 1 : 0;
        return made ?? [piece];
      } catch (error) {
        console.warn(error);
        failed += 1;
        return [piece];
      }
    });
    if (done) numbers.set({ cut: `${digits(performance.now() - start, 2)} ms` });
    count();
    if (failed) say("One piece could not be cut cleanly, so it stays whole. Try a slightly different line.");
    else if (pieces.length >= MOST) say(`That makes ${pieces.length} pieces, which is enough for this demo. Press “Start again” for a new one.`);
    else if (done) say(`${done === 1 ? "One new piece" : `${done} new pieces`}. Each one keeps the motion it had and falls as a body of its own.`);
    else say("Nothing under this line to cut. Drag across the shape.");
  }

  canvas.addEventListener("pointerdown", (e) => {
    if (drag.value !== "grab") return;
    const { origin, direction } = view.ray(e);
    const hit = world.raycast(origin, direction);
    if (!hit.length || hit[0] === 0) return;
    const target = [hit[2], hit[3], hit[4]];
    grabbed = { body: hit[0], local: world.toLocal(hit[0], target), target };
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (grabbed) grabbed.target = view.unproject(e, grabbed.target);
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (grabbed = null));

  restart(true);
  return {
    frame(dt) {
      blade.tick(dt);
      if (grabbed) world.drag(grabbed.body, grabbed.local, grabbed.target, 8);
      const before = watch.value;
      const start = performance.now();
      const steps = world.advance(dt);
      if (steps) {
        const each = (performance.now() - start) / steps;
        watch.value = before + (each - before) * (before ? 0.05 : 1);
      }

      view.clear();
      view.floor(4);
      const all = world.transforms();
      const items = pieces.map(({ body, look }) => ({
        mesh: look,
        place: all.subarray(7 * body, 7 * body + 3),
        turn: all.subarray(7 * body + 3, 7 * body + 7),
        color: mix(colors.s1, colors.stage, 0.09 * (body % 4)),
        core: mix(colors.s2, colors.stage, 0.09 * (body % 4)),
      }));
      solids.draw(items, { shadows: true });
      if (hulls.checked) {
        pieces.forEach((piece, i) => {
          piece.hull ??= vectors(world.solidEdges(piece.body));
          const { place, turn } = items[i];
          const put = (p) => mulAdd(place, rotate(turn, p), 1);
          for (let k = 0; k < piece.hull.length; k += 2) view.line(put(piece.hull[k]), put(piece.hull[k + 1]), colors.ink, 1.2);
        });
      }
      if (grabbed) view.dot(grabbed.target, 6, colors.ink, { lift: 100 });
      view.flush();
      blade.draw();
      numbers.set({ step: `${digits(watch.value, 2)} ms` });
    },
  };
}
