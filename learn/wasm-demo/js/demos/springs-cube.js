// A block of springs in 3D that falls on the floor. The pointer can pull and turn it.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { Skin, Solids } from "../solids.js";

const SHAPES = {
  cube: { counts: [8, 8, 8], height: 0.5, turn: [0.5, 0.6] },
  tower: { counts: [4, 13, 4], height: 0.55, turn: [0, 0.12] },
  mat: { counts: [13, 3, 13], height: 0.55, turn: [0.35, 0.3] },
};
const [SPACING, MASS, FRICTION] = [0.05, 0.002, 0.6];
const FRAME = 1 / 60;
const STEPS = 8;
/** The hand is not faster than 6 m/s, also when the pointer jumps. */
const HAND = 0.1;
const NOTHING = new Float32Array(0);

/** The squares on the outside of a block, as two triangles each, and their sides. */
function outside([columns, rows, layers]) {
  const at = (x, y, z) => (z * rows + y) * columns + x;
  const triangles = [];
  const edges = new Set();
  const square = (a, b, c, d) => {
    triangles.push(a, b, c, a, c, d);
    for (const [p, q] of [[a, b], [b, c], [c, d], [d, a]]) edges.add(p < q ? `${p} ${q}` : `${q} ${p}`);
  };
  const [right, low, back] = [columns - 1, rows - 1, layers - 1];
  for (let x = 0; x < right; x++) {
    for (let y = 0; y < low; y++) {
      square(at(x, y, 0), at(x + 1, y, 0), at(x + 1, y + 1, 0), at(x, y + 1, 0));
      square(at(x, y, back), at(x, y + 1, back), at(x + 1, y + 1, back), at(x + 1, y, back));
    }
    for (let z = 0; z < back; z++) {
      square(at(x, 0, z), at(x, 0, z + 1), at(x + 1, 0, z + 1), at(x + 1, 0, z));
      square(at(x, low, z), at(x + 1, low, z), at(x + 1, low, z + 1), at(x, low, z + 1));
    }
  }
  for (let y = 0; y < low; y++) {
    for (let z = 0; z < back; z++) {
      square(at(0, y, z), at(0, y + 1, z), at(0, y + 1, z + 1), at(0, y, z + 1));
      square(at(right, y, z), at(right, y, z + 1), at(right, y + 1, z + 1), at(right, y + 1, z));
    }
  }
  return { triangles: new Uint32Array(triangles), edges: [...edges].flatMap((e) => e.split(" ").map(Number)) };
}

export function mount(root, { SpringLab }) {
  const canvas = stage(root, "A block of springs that falls on the floor. Pull it with the pointer, or drag beside it to turn the view.", "tall");
  legend(root, [["s1", "At rest"], ["s2", "Stretched or pressed"]]);
  const say = caption(root);
  const bar = controls(root);
  const shape = bar.select("Shape", [["cube", "Cube"], ["tower", "Tower"], ["mat", "Mat"]], "cube", () => restart());
  const inside = bar.toggle("Look inside", false, () => talk());
  const stiffness = bar.slider("Stiffness", { min: 1.5, max: 3.4, step: 0.1, value: 2.6, format: (v) => `${digits(10 ** v, 2)} N/m` }, () => restart());
  const damping = bar.slider("Damping", { min: 0, max: 0.2, step: 0.01, value: 0.02, format: (v) => `${v} N·s/m` }, () => restart());
  bar.button("Drop it again", () => restart());
  const numbers = readouts(root, { masses: "Masses", springs: "Springs", most: "Largest change of a length", passes: "Rounds over all springs in a picture", time: "Computing time for a picture" });
  const view = new View(canvas, { target: [0, 0.3, 0], fit: [0.62, 0.46], yaw: 0.6, pitch: 0.24 });
  const solids = new Solids(view);
  const watch = new Stopwatch();
  let lab = null;
  let springs = null;
  let positions = null;
  let skin = null;
  let net = null;
  let held = null;

  function talk() {
    say(inside.checked
      ? "Each mass has springs to all its neighbors, up to 26 of them. The ones over the corners keep the block from folding flat."
      : "The block squeezes when it lands, and the springs push it up again. Take a corner to lift it, throw it or tip it over.");
    view.dirty = true;
  }

  function restart() {
    lab?.free();
    for (const mesh of [skin, net]) if (mesh) solids.free(mesh);
    const { counts, height, turn } = SHAPES[shape.value];
    lab = new SpringLab(...counts, SPACING, MASS, 10 ** stiffness.value, damping.value);
    lab.setFloor(0, FRICTION);
    lab.place(height, ...turn);
    springs = lab.springs();
    positions = lab.positions();
    const { triangles, edges } = outside(counts);
    skin = new Skin(triangles, new Float32Array(triangles.length / 3), positions);
    // All threads of the grid as lines, and not only the sharp edges.
    skin.ends = edges;
    skin.lines = new Float32Array(3 * edges.length);
    net = { faces: NOTHING, lines: new Float32Array(3 * springs.length), triangles: [], points: [], cuts: [] };
    held = null;
    [view.target[0], view.target[2]] = [0, 0];
    watch.value = 0;
    numbers.set({ masses: positions.length / 3, springs: springs.length / 2 });
    update();
    talk();
  }

  /** Moves the meshes to the masses, and colors each triangle by the springs at its corners. */
  function update() {
    positions = lab.positions();
    const stretch = lab.stretch();
    if (inside.checked) {
      for (let k = 0; k < springs.length; k++) for (let c = 0; c < 3; c++) net.lines[3 * k + c] = positions[3 * springs[k] + c];
      net.moved = true;
    } else {
      const strain = new Float32Array(positions.length / 3);
      stretch.forEach((s, i) => {
        strain[springs[2 * i]] += Math.abs(s);
        strain[springs[2 * i + 1]] += Math.abs(s);
      });
      const { triangles, cuts } = skin;
      for (let i = 0; i < cuts.length; i++) {
        const sum = strain[triangles[3 * i]] + strain[triangles[3 * i + 1]] + strain[triangles[3 * i + 2]];
        cuts[i] = Math.min(0.2 * sum, 1);
      }
      skin.move(positions);
    }
    numbers.set({ most: `${digits(100 * stretch.reduce((most, s) => Math.max(most, Math.abs(s)), 0), 2)} %` });
  }

  draggable(view, () => {
    // Only masses on the side that faces the reader, or the hand would reach through the block.
    const eye = [Math.cos(view.pitch) * Math.sin(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch) * Math.cos(view.yaw)];
    const seen = new Set();
    const { faces, triangles } = skin;
    triangles.forEach((v, k) => {
      const facing = faces[7 * k + 3] * eye[0] + faces[7 * k + 4] * eye[1] + faces[7 * k + 5] * eye[2];
      if (inside.checked || facing > 0) seen.add(v);
    });
    return [...seen].map((i) => ({
      at: [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]],
      reach: 25,
      move: ([x, y, z]) => {
        const limit = (v) => Math.max(-1.2, Math.min(1.2, v));
        held = { ...(held ?? { i, hand: [0, 1, 2].map((c) => positions[3 * i + c]) }), goal: [limit(x), Math.max(0.01, Math.min(0.8, y)), limit(z)] };
      },
    }));
  });
  const letGo = () => {
    if (held) lab.release();
    held = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function step() {
    if (held) {
      const way = held.goal.map((g, c) => g - held.hand[c]);
      const part = Math.min(1, HAND / Math.max(Math.hypot(...way), 1e-9));
      held.hand = held.hand.map((x, c) => x + part * way[c]);
      lab.grab(held.i, ...held.hand);
    }
    return lab.step("xpbd", FRAME, STEPS);
  }

  /** The view goes slowly to the middle of the block, so that it stays in the picture. */
  function follow() {
    if (held || view.busy) return;
    const count = positions.length / 3;
    for (const c of [0, 2]) {
      let sum = 0;
      for (let i = c; i < positions.length; i += 3) sum += positions[i];
      view.target[c] += 0.08 * (sum / count - view.target[c]);
    }
    // After a hard throw it may be far away from the floor that is drawn.
    if (Math.hypot(view.target[0], view.target[2]) > 1.5) restart();
  }

  function draw() {
    view.clear();
    view.floor(1, 0.25);
    if (inside.checked) solids.draw([{ mesh: net, color: mix(colors.s1, colors.stage, 0.2) }]);
    else solids.draw([{ mesh: skin, color: colors.s1, core: colors.s2 }], { shadows: true });
    if (held) view.ball(held.hand, 0.014, colors.ink);
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      const passes = watch.run(step);
      update();
      follow();
      numbers.set({ passes, time: `${digits(watch.value, 2)} ms` });
      draw();
      view.dirty = false;
    },
  };
}
