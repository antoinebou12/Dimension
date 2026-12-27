// One cut through a small block of jelly in slow motion: from a plane to two soft bodies.

import { View, colors, fade, mix } from "../view.js";
import { caption, legend, player, readouts, stage } from "../ui.js";
import { add, dot, normalize, scale, sub, vectors } from "../math.js";
import { split } from "../mesh.js";
import { middle } from "../tetrahedra.js";

const CELLS = [3, 2, 2];
const SPACING = 0.5;
const DENSITY = 800;
const RADIUS = 0.36 * SPACING;
const NORMAL = normalize([1, 0.34, 0.12]);
const OFFSET = 0.13;
/** Gaps between the tetrahedra, so that you can tell them apart. */
const SHRINK = 0.84;

export function mount(root, { PhysicsWorld }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "The steps of one cut through a block of tetrahedra"), { fit: [1.35, 1], target: [0, 0, 0], yaw: 0.35, pitch: 0.3 });
  const steps = player(left, { label: "Step", interval: 2.6, onChange: (step) => enter(step) });
  const say = caption(left);
  legend(right, [["shape", "Tetrahedron that stays"], ["s1", "New, in front of the cut"], ["s2", "New, behind the cut"], ["s3", "Corner moved onto the cut"]]);
  const numbers = readouts(right, { hit: "Tetrahedra that are cut", tetrahedra: "Tetrahedra now", vertices: "Vertices now", volume: "Volume at rest" });

  const block = (y) => {
    const world = new PhysicsWorld();
    world.addSoftBox([0, y, 0], CELLS, SPACING, DENSITY, 6e4, 0.35);
    world.setSoftDamping(0, 10);
    return world;
  };
  /** The four corners of each tetrahedron of a body. */
  const corners = (world, body) => {
    const points = vectors(world.particles());
    const all = world.softTetrahedra(body);
    return Array.from({ length: all.length / 4 }, (_, i) => [0, 1, 2, 3].map((k) => points[all[4 * i + k]]));
  };
  const name = (p) => p.map((x) => Math.round(1e4 * x)).join(" ");
  const names = (tet) => tet.map(name).sort().join("|");

  // The same block before and after the cut. What is new follows from the difference.
  const world = block(0);
  const old = corners(world, 0);
  const places = new Set(vectors(world.particles()).map(name));
  const volume = world.softVolume(0)[1];
  const bodies = world.cutSoftBody(0, NORMAL, OFFSET);
  const points = vectors(world.particles());
  const ahead = (tet) => dot(NORMAL, middle(tet)) > OFFSET;
  const now = [...bodies].flatMap((body) => corners(world, body)).map((tet) => ({ tet, front: ahead(tet) }));
  const whole = new Set(old.map(names));
  const kept = new Set(now.map(({ tet }) => names(tet)));
  for (const part of now) part.isNew = !whole.has(names(part.tet));
  const hit = old.filter((tet) => !kept.has(names(tet)));
  // Both sides have their own copy of the vertices on the cut.
  const seen = new Set();
  const onCut = points.filter((p) => seen.has(name(p)) || !seen.add(name(p)));
  const snapped = onCut.filter((p) => places.has(name(p)));
  const added = onCut.filter((p) => !places.has(name(p)));
  const total = [...bodies].reduce((sum, body) => sum + world.softVolume(body)[1], 0);
  const amounts = { before: [old.length, places.size], after: [now.length, points.length] };
  world.free();

  let live = null;
  let dirty = true;

  /** Lets both pieces fall. */
  function drop() {
    live?.free();
    live = block(0);
    const parts = live.cutSoftBody(0, NORMAL, OFFSET);
    live.addGround(-0.5 * CELLS[1] * SPACING - 0.15 - RADIUS);
    for (const body of parts) {
      const front = ahead(corners(live, body)[0]);
      live.pushSoftBody(body, scale(NORMAL, (front ? 0.5 : -0.5) * live.softVolume(body)[1] * DENSITY));
    }
  }

  function enter(step) {
    if (step === 6) drop();
    const [tetrahedra, vertices] = step < 4 ? amounts.before : amounts.after;
    numbers.set({
      hit: hit.length, tetrahedra, vertices: step === 3 ? amounts.before[1] + added.length : vertices,
      volume: `${((100 * (step < 4 ? volume : total)) / volume).toFixed(2)} %`,
    });
    say([
      `Jelly is a block of small tetrahedra, here ${old.length}. Each one knows its shape at rest and pulls its corners back to it.`,
      `The plane passes through ${hit.length} of them, the dark ones. The others do not change at all.`,
      `Where the plane passes very close to a corner, it would leave a splinter. So ${snapped.length} corners simply count as lying on the cut. Nothing moves; the cut makes a small detour.`,
      `Everywhere else, a new vertex appears where an edge crosses the plane: ${added.length} here. Its place, its speed and its rest shape are the same mix of the two ends.`,
      "Each side is filled with tetrahedra again. Every face is split from its corner with the lowest number, so two neighbors always split it in the same way.",
      "Tetrahedra that share a face stay together. No face reaches across the cut, so there are two bodies, and each one gets its own copy of the vertices on the cut.",
      "Now both are soft bodies like any other. They collide with each other: vertices of one against the triangles of the other.",
    ][step]);
    dirty = true;
  }

  function solid(tet, color, shift = [0, 0, 0]) {
    const center = middle(tet);
    const p = tet.map((corner) => add(add(center, scale(sub(corner, center), SHRINK)), shift));
    for (const [a, b, c] of [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]]) {
      const face = [p[a], p[b], p[c]];
      const n = normalize([
        (face[1][1] - face[0][1]) * (face[2][2] - face[0][2]) - (face[1][2] - face[0][2]) * (face[2][1] - face[0][1]),
        (face[1][2] - face[0][2]) * (face[2][0] - face[0][0]) - (face[1][0] - face[0][0]) * (face[2][2] - face[0][2]),
        (face[1][0] - face[0][0]) * (face[2][1] - face[0][1]) - (face[1][1] - face[0][1]) * (face[2][0] - face[0][0]),
      ]);
      const fill = view.shade(color, n);
      view.polygon(face, { fill, stroke: mix(fill, colors.stage, 0.4), width: 0.7, cull: true });
    }
  }

  function draw() {
    const { step } = steps;
    view.clear();
    const side = (front) => (front ? colors.s1 : colors.s2);
    if (step < 2) {
      for (const tet of old) solid(tet, step === 1 && hit.includes(tet) ? mix(colors.shape, colors.ink, 0.5) : colors.shape);
    } else if (step < 4) {
      // Only what is cut, so that the corners inside can be seen.
      for (const tet of hit) for (const [a, b] of [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]]) view.line(tet[a], tet[b], fade(colors.ink, 0.35), 1);
      snapped.forEach((p) => view.dot(p, 6, colors.s3, { lift: 50 }));
      if (step === 3) added.forEach((p) => view.dot(p, 5, colors.ink, { lift: 50 }));
    } else if (step < 6) {
      const gap = step === 5 ? 0.16 : 0;
      for (const { tet, front, isNew } of now) solid(tet, isNew ? side(front) : colors.shape, scale(NORMAL, front ? gap : -gap));
    } else {
      view.floor(2, 0.5, -0.5 * CELLS[1] * SPACING - 0.15);
      const at = vectors(live.particles());
      for (const body of [0, 1]) {
        const cut = live.softCutFaces(body);
        view.mesh(at, live.softSurface(body), colors.shape, { colorOf: (i) => (cut[i] ? side(body === 0 ? frontFirst : !frontFirst) : colors.shape) });
      }
    }
    if (step === 1 || step === 2 || step === 3) plane();
    view.flush();
  }

  const frontFirst = now[0].front;

  function plane() {
    const u = normalize(sub([0, 1, 0], scale(NORMAL, NORMAL[1])));
    const v = [NORMAL[1] * u[2] - NORMAL[2] * u[1], NORMAL[2] * u[0] - NORMAL[0] * u[2], NORMAL[0] * u[1] - NORMAL[1] * u[0]];
    const at = (a, b) => add(scale(NORMAL, OFFSET), add(scale(u, a), scale(v, b)));
    view.polygon([at(-0.75, -0.75), at(0.75, -0.75), at(0.75, 0.75), at(-0.75, 0.75)], { stroke: colors.ink, fill: fade(colors.ink, 0.08), width: 1.5 });
  }

  steps.setMax(6);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (steps.step === 6) {
        live.advance(dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
