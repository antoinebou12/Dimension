// A model from distance fields: a tree of shapes and operations, drawn by rays, as a slice and as a mesh.

import { EXAMPLES, TreePanel, flatten } from "../field-tree.js";
import { FieldPicture } from "../field-picture.js";
import { unpack } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, fade, rgb } from "../view.js";

/** The room for the model: from −ROOM to ROOM in all directions. */
const ROOM = 1.15;
const SLICE = [252, 168];

export function mount(root, { FieldModel }) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, [name]]) => [id, name]), "mug", (id) => {
    cutOpen.checked = id === "shells";
    panel.load(EXAMPLES[id][1]());
  });
  const top = h("div", { class: "main-side" });
  root.append(top);
  const [left, right] = [h("div"), h("div", { class: "panel" })];
  top.append(left, right);
  const view = new View(stage(left, "The model, drawn with one ray for each pixel. Drag to turn it.", "tall grab"), { target: [0, -0.1, 0], fit: [1.75, 1.3], yaw: 0.55, pitch: 0.42 });
  const say = caption(left);
  const bar = controls(left);
  const cutOpen = bar.toggle("Cut open", false, () => (dirty = true));
  const steps = bar.toggle("Steps of the rays", false, () => {
    dirty = true;
    if (steps.checked) say("Bright pixels needed many steps. Rays that just miss an edge are the slowest, because the surface is always near.");
  });
  const lines = bar.toggle("Distance on the floor", false, () => (dirty = true));

  const lower = h("div", { class: "pair" });
  root.append(lower);
  const [sliceBox, meshBox] = [h("div", {}, h("h3", {}, "A slice")), h("div", {}, h("h3", {}, "Triangles"))];
  lower.append(sliceBox, meshBox);
  const slice = new View(stage(sliceBox, "A slice through the distances. Move the pointer to ask for a distance, and drag the dots."), { flat: true, target: [0, -0.1, 0], fit: [1.75, 1.17] });
  legend(sliceBox, [["low", "Inside"], ["high", "Outside"], ["s2", "Nearest surface"]]);
  const sliceBar = controls(sliceBox);
  const depth = sliceBar.slider("Place of the slice", { min: -1, max: 1, step: 0.01, value: 0, format: (v) => `${v.toFixed(2)} m` }, () => (dirty = sliced = true));
  const solid = new View(stage(meshBox, "The model as triangles from marching cubes. Drag to turn it."), { target: [0, -0.1, 0], fit: [1.75, 1.17], yaw: 0.55, pitch: 0.42 });
  const meshBar = controls(meshBox);
  const cells = meshBar.slider("Cells along each side", { min: 8, max: 72, value: 32 }, () => (wait = 0.12));
  meshBar.button("Save as STL", () => save());
  const numbers = readouts(root, { draw: "Time for the picture", distance: "Distance at the pointer", triangles: "Triangles", mesh: "Time for the triangles" });

  const picture = new FieldPicture(view);
  const map = new Pixels(...SLICE);
  let model = null;
  let mesh = null;
  let pointer = null;
  let dirty = true;
  let sliced = true;
  /** Seconds until the triangles follow. They are too slow for each move of a slider. */
  let wait = 0;

  const panel = new TreePanel(right, EXAMPLES.mug[1](), { onChange: () => rebuild(), onSay: say });
  panel.onSelect = () => (slice.dirty = true);

  function rebuild() {
    model?.free();
    model = new FieldModel(new Float64Array(flatten(panel.tree)));
    picture.load(model);
    dirty = sliced = true;
    wait = 0.12;
  }

  draggable(slice, () => panel.free().map((node) => ({
    at: [node.at[0], node.at[1], 0],
    reach: 22,
    move: ([x, y], event) => {
      if (event.type === "pointerdown") {
        panel.past.push(JSON.stringify(panel.tree));
        panel.selected = node;
        panel.show();
        return;
      }
      [node.at[0], node.at[1]] = [x, y].map((v) => Math.max(-ROOM, Math.min(ROOM, Math.round(100 * v) / 100)));
      panel.moved();
    },
  })));
  slice.canvas.addEventListener("pointermove", (event) => {
    pointer = slice.unproject(event);
    slice.dirty = true;
  });
  slice.canvas.addEventListener("pointerleave", () => {
    pointer = null;
    slice.dirty = true;
  });

  function drawSlice() {
    const half = SLICE[0] / 2 / Math.min(SLICE[0] / slice.width, SLICE[1] / slice.height) / slice.scale;
    if (sliced) {
      sliced = false;
      const distances = model.slice(slice.target[0], slice.target[1], depth.value, half, ...SLICE);
      const step = (2 * half) / SLICE[0];
      const [low, high, ink] = [rgb(colors.low), rgb(colors.high), rgb(colors.ink)];
      const paper = rgb(colors.mid);
      map.paint((i) => {
        const d = distances[i];
        const end = d < 0 ? low : high;
        const share = 0.28 + 0.6 * Math.min(1, Math.abs(d) / 0.9);
        // A line every 10 cm, and a strong one at the surface.
        const line = Math.max(0, 1 - Math.abs(((((d * 10 + 0.5) % 1) + 1) % 1) - 0.5) / (10 * step));
        const surface = Math.max(0, Math.min(1, 1.7 - Math.abs(d) / step));
        return paper.map((c, k) => {
          const base = c + (end[k] - c) * share;
          return base + (ink[k] - base) * Math.max(0.3 * line, surface);
        });
      });
    }
    slice.clear();
    map.fit(slice, { smooth: true });
    if (pointer) {
      const d = model.distance(pointer[0], pointer[1], depth.value);
      // The direction in which the distance changes the most leads to the nearest surface.
      const e = 1e-3;
      const slope = [[e, 0], [0, e]].map(([x, y]) => model.distance(pointer[0] + x, pointer[1] + y, depth.value) - model.distance(pointer[0] - x, pointer[1] - y, depth.value));
      const long = Math.hypot(...slope) || 1;
      const [, , , k] = slice.project(pointer);
      const c = slice.context;
      const [x, y] = slice.project([pointer[0], pointer[1], 0]);
      c.beginPath();
      c.arc(x, y, Math.abs(d) * k, 0, 7);
      c.fillStyle = fade(colors.s2, 0.14);
      c.fill();
      c.strokeStyle = colors.s2;
      c.lineWidth = 2;
      c.stroke();
      slice.arrow([pointer[0], pointer[1], 0], [pointer[0] - (d * slope[0]) / long, pointer[1] - (d * slope[1]) / long, 0], colors.s2, 2);
      numbers.set({ distance: `${digits(d, 2)} m` });
    }
    for (const node of panel.free()) {
      const active = node === panel.selected;
      slice.dot([node.at[0], node.at[1], 0], active ? 9 : 6, active ? colors.s1 : colors.ink, { lift: 3 });
    }
    slice.flush();
  }

  function triangulate() {
    const start = performance.now();
    mesh = unpack(model.mesh(cells.value, 0, ROOM));
    numbers.set({ mesh: `${(performance.now() - start).toFixed(1)} ms`, triangles: (mesh.triangles.length / 3).toLocaleString("en") });
    solid.dirty = true;
  }

  /** Two centimeters in the file for each meter here, so the model fits on a small printer. */
  function save() {
    const size = 20;
    const total = mesh.triangles.length / 3;
    const data = new DataView(new ArrayBuffer(84 + 50 * total));
    data.setUint32(80, total, true);
    mesh.triangles.forEach((v, i) => {
      const at = 84 + 50 * Math.floor(i / 3) + 12 + 12 * (i % 3);
      const [x, y, z] = mesh.points[v];
      // In files for printers, z goes up.
      [x, -z, y].forEach((value, k) => data.setFloat32(at + 4 * k, size * value, true));
    });
    const link = h("a", { href: URL.createObjectURL(new Blob([data], { type: "model/stl" })), download: `${example.value}.stl` });
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }

  rebuild();
  wait = 0;
  say(picture.gl
    ? "Pick a node of the tree to change its numbers. Each change shows up at once, because nothing has to be computed in advance."
    : "This browser has no WebGL 2, so you only see the slice and the triangles.");
  return {
    redraw() {
      dirty = sliced = solid.dirty = true;
    },
    frame(dt) {
      if (dirty || view.dirty) {
        view.clear();
        const spent = picture.draw({ ground: -1.02, cut: cutOpen.checked ? depth.value : undefined, steps: steps.checked, lines: lines.checked });
        if (spent !== null) numbers.set({ draw: `${spent.toFixed(1)} ms` });
        if (dirty) slice.dirty = true;
        dirty = view.dirty = false;
      }
      if (slice.dirty) {
        slice.dirty = false;
        drawSlice();
      }
      if (wait > 0 || !mesh) {
        wait -= dt;
        if (wait <= 0) triangulate();
      }
      if (solid.dirty) {
        solid.dirty = false;
        solid.clear();
        solid.mesh(mesh.points, mesh.triangles, colors.s3);
        solid.flush();
      }
    },
  };
}
