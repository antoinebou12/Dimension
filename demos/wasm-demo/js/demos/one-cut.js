// One flat cut in slow motion, from a closed surface to bodies that fall.

import { View, colors, fade, mix } from "../view.js";
import { Solids, solid } from "../solids.js";
import { caption, digits, legend, player, readouts, stage } from "../ui.js";
import { add, dot, rotate, scale, vectors } from "../math.js";
import { split } from "../mesh.js";

const DENSITY = 400;
/** The plane is all points at this height. */
const HEIGHT = 0.47;
const UP = [0, 1, 0];
/** Just below the duck. */
const GROUND = -0.64;

export function mount(root, { PhysicsWorld, TriMesh, duck }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "The steps of one flat cut through a duck"), { fit: [2.1, 1.5], target: [0, 0.3, 0], yaw: 0.45, pitch: 0.22 });
  const solids = new Solids(view);
  const steps = player(left, { label: "Step", interval: 2.4, onChange: (step) => enter(step) });
  const say = caption(left);
  legend(right, [["s1", "Outside"], ["s2", "Cut faces"], ["s3", "Second and third part"]]);
  const numbers = readouts(right, { volume: "Volume of all parts", open: "Open edges", first: "Largest part", second: "Second part", third: "Third part" });

  const whole = duck(24);
  const onPlane = (t) => t.every((p) => Math.abs(dot(UP, p) - HEIGHT) < 2e-4);
  const skin = solid(vectors(whole.positions), whole.indices);
  // The same blade as in `split_by_plane`: a box that is larger than the shape, with one side on the plane.
  const blade = TriMesh.cuboid([1.7, 0.8, 1]).moved([0, HEIGHT - 0.8, 0]);
  const cut = whole.cut(blade);
  const [points, ends] = [vectors(cut.positions()), cut.lines()];
  const line = Array.from({ length: ends.length / 2 }, (_, i) => [points[ends[2 * i]], points[ends[2 * i + 1]]]);
  cut.free();
  blade.free();
  const parts = whole.splitByPlane(UP, HEIGHT).flatMap((side, i) => side.looseParts().map((mesh) => ({ mesh, above: i === 0 })));
  for (const part of parts) {
    Object.assign(part, { volume: part.mesh.volume, open: part.mesh.openEdges, look: solid(vectors(part.mesh.positions), part.mesh.indices, onPlane) });
  }
  parts.sort((a, b) => b.volume - a.volume);
  const sum = parts.reduce((total, p) => total + p.volume, 0);
  const rank = (i) => (parts[i] ? `${digits((100 * parts[i].volume) / whole.volume, 2)} %` : "–");
  numbers.set({
    volume: `${((100 * sum) / whole.volume).toFixed(2)} %`,
    open: parts.reduce((total, p) => total + p.open, 0),
    first: rank(0), second: rank(1), third: rank(2),
  });

  let world = null;
  let dirty = true;

  /** All parts as bodies, a bit above the ground. */
  function drop() {
    world?.free();
    world = new PhysicsWorld();
    world.solver = "avbd";
    world.addGround(GROUND);
    for (const part of parts) {
      part.body = world.addMesh(part.mesh.positions, part.mesh.indices, DENSITY);
      const t = world.transforms().subarray(7 * part.body);
      part.center = [t[0], t[1], t[2]];
      part.hull = vectors(world.solidEdges(part.body));
      // A small push to the side, or the parts would just stay where they are.
      if (part !== parts[0]) world.applyImpulse(part.body, scale([0.5, 0.4, 0.9], part.volume * DENSITY), part.center);
    }
  }

  function enter(step) {
    if (step === 7) drop();
    say([
      "A solid is a closed surface of triangles. We want to cut it along a plane.",
      "The plane becomes one side of a box that is larger than the whole shape. So a flat cut is the same task as cutting with any other solid.",
      `Both surfaces are cut where they cross. Here that is a closed line around the neck and one around the tail, ${line.length} short pieces in total.`,
      "What is outside of the box is the upper side, and what is inside is the lower side. The box also gives both of them their flat faces, so both are closed.",
      `One side need not be one piece. Neighbors with a common edge belong together, and here that gives ${parts.length} parts.`,
      "The triangles of each part also give its volume, its center of mass, and how hard it is to turn.",
      "For collisions, each part gets the smallest shape around it without dents. Such shapes are fast to test, and the two sides of a flat cut never overlap.",
      "Now every part is a body of its own, and the physics engine moves it.",
    ][step]);
    dirty = true;
  }

  function draw() {
    const { step } = steps;
    view.clear();
    if (step < 3) {
      solids.draw([{ mesh: skin, color: colors.s1 }]);
    } else {
      const t = step === 7 ? world.transforms() : null;
      const tint = (i) => (step >= 4 && i > 0 ? mix(colors.s3, colors.stage, i === 1 ? 0 : 0.35) : colors.s1);
      solids.draw(parts.map((part, i) => {
        const item = { mesh: part.look, color: tint(i), core: colors.s2 };
        if (step < 7) return { ...item, place: gap(part) };
        const turn = [...t.subarray(7 * part.body + 3, 7 * part.body + 7)];
        // The mesh is not relative to the center of mass here, so move that to the origin first.
        const place = [...t.subarray(7 * part.body, 7 * part.body + 3)];
        return { ...item, turn, place: add(place, scale(rotate(turn, part.center), -1)) };
      }));
    }
    if (step === 0) plane();
    if (step === 7) view.floor(3, 1, GROUND);
    if (step === 1 || step === 2) view.wireBox([-1.7, HEIGHT - 1.6, -1], [1.7, HEIGHT, 1], colors.s2, 2);
    if (step === 1) plane();
    if (step === 2) for (const [a, b] of line) view.line(a, b, colors.ink, 3);
    if (step === 5) {
      parts.forEach((part, i) => {
        const at = add(part.center, gap(part));
        view.dot(at, 6, colors.ink);
        view.text(at, rank(i), { dx: 10 });
      });
    }
    if (step === 6) {
      for (const part of parts)
        for (let k = 0; k < part.hull.length; k += 2) {
          const put = (p) => add(add(p, part.center), gap(part));
          view.line(put(part.hull[k]), put(part.hull[k + 1]), colors.ink, 1.3);
        }
    }
    view.flush();
  }

  const gap = (part) => (part.above ? [0, 0.28, 0] : [0, 0, 0]);
  const plane = () =>
    view.polygon([[-1.7, HEIGHT, -1], [1.7, HEIGHT, -1], [1.7, HEIGHT, 1], [-1.7, HEIGHT, 1]], { stroke: colors.s2, fill: fade(colors.s2, 0.2), width: 2 });

  drop();
  steps.setMax(7);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (steps.step === 7) {
        world.advance(dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
