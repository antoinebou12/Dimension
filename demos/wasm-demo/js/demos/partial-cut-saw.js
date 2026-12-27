// A saw goes into a hard solid. It takes a thin slice away, and the solid falls apart only at the end.

import { View, colors, mix } from "../view.js";
import { Solids, solid } from "../solids.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { vectors } from "../math.js";

/** Thickness of the saw blade. */
const KERF = 0.035;
const QUARTER_TURN = [Math.SQRT1_2, Math.SQRT1_2, 0, 0];

export function mount(root, { TriMesh, duck }) {
  const SHAPES = {
    ring: () => TriMesh.ring(0.72, 0.24, 56, 24).turned(QUARTER_TURN),
    lying: () => TriMesh.ring(0.72, 0.24, 56, 24),
    duck: () => duck(24),
    block: () => TriMesh.cuboid([0.8, 0.62, 0.6]),
  };
  const view = new View(stage(root, "A solid with a groove from a saw", "tall"), { fit: [1.7, 1.2], target: [0, 0.05, 0], yaw: 0.55, pitch: 0.3 });
  const solids = new Solids(view);
  legend(root, [["s1", "Outside"], ["s2", "Cut faces"], ["shape", "Saw"]]);
  const say = caption(root);
  const bar = controls(root);
  const shape = bar.select("Shape", [["ring", "Ring, upright"], ["lying", "Ring, lying"], ["duck", "Duck"], ["block", "Block"]], "ring", () => load());
  const depth = bar.slider("Depth of the saw", { min: 0, max: 100, value: 0, format: (v) => `${v} %` }, () => stop());
  const place = bar.slider("Place", { min: -60, max: 60, value: 0, format: (v) => `${v} %` }, () => stop());
  bar.button("Saw for me", () => {
    [depth.value, sawing] = [0, true];
    changed = true;
  });
  const numbers = readouts(root, { pieces: "Pieces", taken: "Taken away as dust", open: "Open edges", time: "Time of this cut" });

  let mesh = null;
  let size = null;
  let parts = [];
  let apart = 0; // how far loose pieces have moved away from each other
  let sawing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let changed = true;
  let clock = 0;

  function stop() {
    sawing = false;
    changed = true;
  }

  function load() {
    mesh?.free();
    const made = SHAPES[shape.value]();
    const points = vectors(made.positions);
    const [low, high] = [Math.min, Math.max].map((pick) => [0, 1, 2].map((k) => points.reduce((m, p) => pick(m, p[k]), points[0][k])));
    mesh = made.moved(low.map((l, k) => -(l + high[k]) / 2));
    made.free();
    size = high.map((h, k) => (h - low[k]) / 2);
    changed = true;
  }

  /** The part of the saw that has gone through, as a flat box. It reaches out at the top and the sides. */
  function saw() {
    const x = (place.value / 100) * size[0] + 0.0013;
    const bottom = size[1] + 0.01 - (depth.value / 100) * (2 * size[1] + 0.05);
    const top = size[1] + 0.35;
    return { x, half: [KERF / 2, (top - bottom) / 2, size[2] + 0.12], y: (top + bottom) / 2 };
  }

  function cut() {
    changed = false;
    parts.forEach((part) => solids.free(part.look));
    const start = performance.now();
    const { x, y, half } = saw();
    const box = TriMesh.cuboid(half);
    const blade = box.moved([x, y, 0]);
    const rest = depth.value > 0 ? mesh.subtract(blade) : mesh.moved([0, 0, 0]);
    const loose = rest.looseParts();
    const spent = performance.now() - start;
    const onSaw = (t) => [-1, 1].some((s) => t.every((p) => Math.abs(p[0] - x - s * half[0]) < 1e-5)) || t.every((p) => Math.abs(p[1] - y + half[1]) < 1e-5);
    numbers.set({ pieces: loose.length, taken: `${digits(100 * (1 - rest.volume / mesh.volume), 2)} %`, open: rest.openEdges, time: `${digits(spent, 2)} ms` });
    const through = loose.length > 1;
    if (!through) apart = 0;
    parts = loose.map((part, i) => {
      const points = vectors(part.positions);
      const side = Math.sign(points.reduce((sum, p) => sum + p[0] - x, 0));
      const look = solid(points, part.indices, onSaw);
      part.free();
      return { look, side: through ? side : 0, i };
    });
    [box, blade, rest].forEach((m) => m.free());
    const isRing = shape.value === "ring" || shape.value === "lying";
    if (through) say(`The saw is through: ${loose.length} pieces that share no edge any more.`);
    else if (depth.value === 0) say("Move the saw down. Whatever lies in its way becomes dust, so a groove is as wide as the blade.");
    else if (isRing && depth.value > (100 * 0.24) / size[1]) say("The ring is cut through at the top, and still it is one piece: you can walk around the other way. A ring takes a second cut to fall apart.");
    else say("Only a groove so far. The part below it holds both sides together, so this is still one closed solid.");
  }

  load();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (sawing) {
        clock += dt;
        if (clock > 0.05) {
          clock = 0;
          depth.value += 1;
          changed = true;
          if (depth.value >= 100) sawing = false;
        }
      }
      if (changed) cut();
      apart = parts.length > 1 ? Math.min(0.12, apart + 0.25 * dt) : 0;
      view.clear();
      const { x, y, half } = saw();
      const items = parts.map(({ look, side, i }) => ({
        mesh: look, place: [side * apart, 0, 0], color: mix(colors.s1, colors.stage, 0.14 * (i % 4)), core: mix(colors.s2, colors.stage, 0.1 * (i % 4)),
      }));
      solids.draw(items);
      view.wireBox([x - half[0], y - half[1], -half[2]], [x + half[0], y + half[1], half[2]], mix(colors.shape, colors.ink, 0.35), 1.5);
      view.flush();
    },
  };
}
