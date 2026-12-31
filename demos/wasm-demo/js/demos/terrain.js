// Balls, capsules and boxes on hills. For the picked one, the picture shows which triangles were checked.

import { Hills } from "../hills.js";
import { View, WorldPainter, colors, fade, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { mulAdd } from "../math.js";

const [COLUMNS, ROWS, SPACING] = [41, 33, 0.2];
const LANDS = {
  hills: ["Hills", (x, z) => 0.55 * Math.sin(1.1 * x) * Math.cos(0.9 * z) + 0.22 * Math.sin(2.3 * x + 1.3 * z)],
  valley: ["Valley", (x, z) => 0.11 * x * x + 0.06 * Math.sin(3 * x) * Math.cos(2.2 * z) - 0.12 * z - 0.6],
  stairs: ["Steps", (x, z) => 0.2 * Math.round(1.1 * (x + 0.25 * z)) + 0.02 * Math.sin(5 * z)],
};
/** A rim that keeps the bodies on the land. */
const rim = (x, z) => 0.9 * (Math.max(0, Math.abs(x) - 3) ** 2 + Math.max(0, Math.abs(z) - 2.2) ** 2);
/** Kind, size in meters. */
const THINGS = [["ball", 0.22], ["box", 0.2], ["capsule", 0.16], ["box", 0.3], ["ball", 0.3], ["capsule", 0.2], ["box", 0.16], ["ball", 0.16], ["box", 0.24]];

export function mount(root, { PhysicsWorld, terrainCells }) {
  const canvas = stage(root, "Bodies that roll and slide over hills. Click one to see the triangles that it was checked against.", "tall");
  const view = new View(canvas, { fit: [6.6, 3.6], target: [0, 0.5, 0], yaw: 0.5, pitch: 0.62 });
  legend(root, [["s2", "Checked triangles"], ["s1", "Picked body"], ["s3", "Other bodies"], ["ink", "Contacts"]]);
  const say = caption(root);
  const numbers = readouts(root, { all: "Triangles in the land", checked: "Checked for the picked body", contacts: "All contacts", time: "Time per step" });
  const bar = controls(root);
  const land = bar.select("Land", Object.entries(LANDS).map(([id, [name]]) => [id, name]), "hills", () => rebuild());
  const box = bar.toggle("Show its box", true);
  const paused = bar.toggle("Pause", false);
  bar.button("Drop them again", () => rebuild());
  const watch = new Stopwatch();
  let [world, hills, painter, ground, picked] = [null, null, null, 0, 0];

  function rebuild() {
    world?.free();
    world = new PhysicsWorld();
    hills = new Hills(COLUMNS, ROWS, SPACING, (x, z) => LANDS[land.value][1](x, z) + rim(x, z));
    ground = hills.addTo(world);
    const bodies = THINGS.map(([kind, r], i) => {
      const at = [1.5 * ((i % 3) - 1) + 0.13 * i, 2 + 0.25 * i, 1.3 * (Math.floor(i / 3) - 1)];
      const mass = 900 * r ** 3;
      const body = kind === "ball" ? world.addSphere(at, r, mass)
        : kind === "box" ? world.addBox(at, [r, 0.7 * r, 1.2 * r], mass) : world.addCapsule(at, r, r, mass);
      world.setOrientation(body, [0.2 * i, 0.31, 0.1 * i, 1]);
      return body;
    });
    picked = bodies[3];
    painter = new WorldPainter(world, { colorOf: (i) => (i === picked ? colors.s1 : colors.s3) });
  }

  canvas.addEventListener("click", (e) => {
    const frame = canvas.getBoundingClientRect();
    const t = world.transforms();
    let best = 30;
    for (let i = 0; i < t.length / 7; i++) {
      if (i === ground) continue;
      const [x, y] = view.project([t[7 * i], t[7 * i + 1], t[7 * i + 2]]);
      const far = Math.hypot(x - (e.clientX - frame.left), y - (e.clientY - frame.top));
      if (far < best) [best, picked] = [far, i];
    }
  });

  function draw() {
    const { cells, bounds } = readCells();
    const checked = new Set(cells.flatMap(([i, j]) => [hills.first(i, j), hills.first(i, j) + 1]));
    view.clear();
    hills.draw(view, (k, height, steep) => {
      if (checked.has(k)) return colors.s2;
      return mix(mix(colors.shape, colors.stage, 0.35 + 0.25 * Math.max(-1, Math.min(1, height))), colors.ink, 0.25 * Math.min(1, 2 * steep));
    });
    painter.draw(view, { hidden: new Set([ground]) });
    const c = world.contacts();
    for (let i = 0; i < c.length; i += 7) {
      const p = [c[i], c[i + 1], c[i + 2]];
      view.dot(p, 2.5, colors.ink, { lift: 50 });
      view.line(p, mulAdd(p, [c[i + 3], c[i + 4], c[i + 5]], -0.3), colors.ink, 1.5, { lift: 50 });
    }
    if (box.checked) view.wireBox(bounds.slice(0, 3), bounds.slice(3), fade(colors.s1, 0.9), 1.5, { lift: 1 });
    view.flush();
    numbers.set({ all: hills.triangles.length, checked: checked.size, contacts: c.length / 7, time: `${digits(watch.value, 2)} ms` });
    say(checked.size
      ? "The box around the body lies over a few cells. Their numbers follow from a division, so nothing has to be searched."
      : "The body is above all land, so there is nothing to check.");
  }

  /** The cells below the box of the picked body, and that box. */
  function readCells() {
    const flat = terrainCells(world, picked, ground);
    const cells = [];
    for (let i = 6; i < flat.length; i += 2) cells.push([flat[i], flat[i + 1]]);
    return { cells, bounds: [...flat.slice(0, 6)] };
  }

  rebuild();
  return {
    frame() {
      if (!paused.checked) watch.run(() => world.step(1 / 60));
      draw();
    },
    redraw: draw,
  };
}
