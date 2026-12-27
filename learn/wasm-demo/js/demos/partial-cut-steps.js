// One cut that ends inside of a block, in slow motion. All pictures show the front of the block.

import { View, colors, fade, mix } from "../view.js";
import { caption, legend, player, readouts, stage } from "../ui.js";
import { dot, normalize, sub, vectors } from "../math.js";
import { split } from "../mesh.js";

const CELLS = [4, 4, 1];
const SPACING = 0.5;
const [WIDE, HIGH, DEEP] = CELLS.map((n) => 0.5 * n * SPACING);
const NORMAL = normalize([1, 0.16, 0]);
const OFFSET = 0.26;
/** The blade comes from above and ends here. */
const TIP = -0.1;
const END = [0, -1, 0, -TIP];
/** Seconds that the walk around a vertex takes for one triangle. */
const PACE = 0.35;

export function mount(root, { PhysicsWorld }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "The steps of a cut that ends inside of a block"), { fit: [1.45, 1.2], target: [0, 0, 0], yaw: 0, pitch: 0, orbit: false });
  const steps = player(left, { label: "Step", interval: 4, onChange: (step) => enter(step) });
  const say = caption(left);
  legend(right, [["s1", "First copy"], ["s2", "Second copy"], ["s3", "Where the cut ends"]]);
  const numbers = readouts(right, { hit: "Tetrahedra that change", tetrahedra: "Tetrahedra now", vertices: "Vertices now", copies: "Copies of this vertex" });

  const block = () => {
    const world = new PhysicsWorld();
    world.addSoftBox([0, 0, 0], CELLS, SPACING, 800, 4e4, 0.35);
    world.setSoftDamping(0, 12);
    world.setGravity([0, 0, 0]);
    return world;
  };
  const name = (p) => p.map((x) => Math.round(1e4 * x)).join(" ");
  /** Points, tetrahedra, and the triangles on the front of a body. */
  const look = (world) => {
    const points = vectors(world.particles());
    const flat = world.softTetrahedra(0);
    const tets = Array.from({ length: flat.length / 4 }, (_, i) => [...flat.subarray(4 * i, 4 * i + 4)]);
    const front = tets.flatMap((tet) => [0, 1, 2, 3].map((k) => tet.filter((_, i) => i !== k)))
      .filter((face) => face.every((v) => points[v][2] > DEEP - 1e-4));
    return { points, tets, front };
  };

  // The same block before and after the cut. What is new follows from the difference.
  const world = block();
  const old = look(world);
  world.cutSoftBodyWith(0, NORMAL, OFFSET, END);
  const now = look(world);
  world.free();
  const corners = ({ points }, tet) => tet.map((v) => name(points[v])).sort().join("|");
  const kept = new Set(now.tets.map((tet) => corners(now, tet)));
  const changed = old.tets.filter((tet) => !kept.has(corners(old, tet))).length;
  const known = new Set(old.points.map(name));
  const height = (p) => dot(NORMAL, p) - OFFSET;
  const isEnd = (p) => Math.abs(p[1] - TIP) < 1e-4 && Math.abs(height(p)) < 1e-4;
  const onFront = (p) => p[2] > DEEP - 1e-4;
  const added = now.points.filter((p) => onFront(p) && !known.has(name(p)));
  const crossings = added.filter((p) => !isEnd(p));
  const tip = added.find(isEnd);

  /** The triangles around a place, in the order of a walk, each with the copy of the vertex it uses. */
  function around(place) {
    const own = now.points.flatMap((p, i) => (name(p) === name(place) ? [i] : []));
    const start = Math.atan2(NORMAL[0], -NORMAL[1]); // the direction in which the cut leaves upward
    const walk = now.front.filter((face) => face.some((v) => own.includes(v))).map((face) => {
      const middle = [0, 1].map((k) => face.reduce((sum, v) => sum + now.points[v][k] / 3, 0));
      const angle = Math.atan2(middle[1] - place[1], middle[0] - place[0]) - start;
      return { face, copy: own.indexOf(face.find((v) => own.includes(v))), angle: (angle + 4 * Math.PI) % (2 * Math.PI) };
    });
    // Clockwise from the cut.
    return { place, copies: own.length, walk: walk.sort((a, b) => b.angle - a.angle) };
  }
  const opened = new Set(crossings.filter((p) => p[1] > TIP).map(name));
  const inside = crossings.filter((p) => p[1] < HIGH - 0.1 && p[1] > TIP + 0.1);
  const walks = [around(inside.reduce((a, b) => (Math.abs(a[1] - 0.45) < Math.abs(b[1] - 0.45) ? a : b))), around(tip)];

  let live = null;
  let time = 0;
  let gap = 0; // how far each side was pulled out
  let dirty = true;

  function enter(step) {
    time = gap = 0;
    live?.free();
    live = step === 6 ? block() : null;
    live?.cutSoftBodyWith(0, NORMAL, OFFSET, END);
    const early = step < 3;
    numbers.set({
      hit: changed, tetrahedra: early ? old.tets.length : now.tets.length, vertices: early ? old.points.length : now.points.length,
      copies: step === 4 || step === 5 ? walks[step - 4].copies : "–",
    });
    say([
      "The front of a thin block of jelly. It is full of tetrahedra, and here you see one side of each at the front. The dark line is the blade. It ends inside.",
      `Only tetrahedra that the blade reaches will change, ${changed} of ${old.tets.length}. The other ones never notice the cut.`,
      "Where an edge of these tetrahedra crosses the plane of the blade, a new vertex splits it, and with it all tetrahedra around that edge. The lowest one is already below the tip.",
      "The blade ends between two of these vertices. So one more goes there, at the green dot. Now the cut follows sides of tetrahedra from the top to its end.",
      "Which tetrahedra still hold together? Walk around a vertex from one to the next, but never across the cut. Here the walk stops at the cut, and the other side needs its own copy of the vertex.",
      "The same walk around the end of the cut. Nothing is in the way below it, so the walk reaches all of them. There is only one copy, and that is why the cut ends here.",
      "Two copies of each vertex above the end, one at the end: pull on both sides, and the cut opens like a zipper.",
    ][step]);
    dirty = true;
  }

  const shown = (color) => ({ fill: color, stroke: mix(color, colors.stage, 0.6), width: 1.2 });

  function triangles({ points, front }, colorOf) {
    for (const face of front) view.polygon(face.map((v) => points[v]), shown(colorOf(face)));
  }

  /** The point of the cut at a height. */
  const onCut = (y) => [(OFFSET - NORMAL[1] * y) / NORMAL[0], y, DEEP];

  function draw() {
    const { step } = steps;
    view.clear();
    const dark = mix(colors.shape, colors.ink, 0.4);
    if (step < 3) {
      triangles(old, (face) => {
        const heights = face.map((v) => height(old.points[v]));
        const reached = Math.min(...heights) < -1e-4 && Math.max(...heights) > 1e-4 && face.some((v) => old.points[v][1] > TIP + 1e-4);
        return step > 0 && reached ? dark : colors.shape;
      });
      if (step === 2) crossings.forEach((p) => view.dot(p, 6, colors.ink, { lift: 5 }));
    } else if (step < 6) {
      const walk = step > 3 ? walks[step - 4] : null;
      const reached = walk?.walk.slice(0, Math.floor(time / PACE) + 1) ?? [];
      const colorsOf = new Map(reached.map(({ face, copy }) => [face, [colors.s1, colors.s2][copy]]));
      triangles(now, (face) => colorsOf.get(face) ?? colors.shape);
      if (walk) view.dot(walk.place, 8, step === 5 ? colors.s3 : colors.ink, { lift: 6 });
      else {
        crossings.forEach((p) => view.dot(p, 6, colors.ink, { lift: 5 }));
        view.dot(tip, 8, colors.s3, { lift: 6 });
      }
    } else {
      const points = vectors(live.particles());
      for (const face of now.front) {
        const middle = [0, 1, 2].map((k) => face.reduce((sum, v) => sum + now.points[v][k] / 3, 0));
        const touches = face.some((v) => opened.has(name(now.points[v])));
        view.polygon(face.map((v) => points[v]), shown(touches ? (height(middle) > 0 ? colors.s2 : colors.s1) : colors.shape));
      }
      now.points.forEach((p, i) => name(p) === name(tip) && view.dot(points[i], 8, colors.s3, { lift: 6 }));
    }
    if (step < 6) view.line(onCut(HIGH + (step < 3 ? 0.14 : 0)), onCut(TIP), step < 3 ? colors.ink : fade(colors.ink, 0.85), step < 3 ? 3.5 : 3, { lift: 4 });
    view.flush();
  }

  /** Pulls both sides apart until the cut gapes. */
  function open(dt) {
    const shift = Math.min(0.28 * dt, 0.34 - gap);
    for (const side of [-1, 1]) live.holdSoftBody(0, [side, 0, 0], WIDE + gap - 0.4 * SPACING, [side * shift, 0, 0]);
    gap += shift;
  }

  steps.setMax(6);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (steps.step > 3) {
        time += dt;
        dirty = true;
      }
      if (live) {
        open(dt);
        live.advance(dt);
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
