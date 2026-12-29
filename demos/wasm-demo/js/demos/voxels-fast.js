// Interactive 3D voxel CSG booleans, density smoothing, and gravity collapse simulation.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const OPS = [
  ["union", "Union (A U B)"],
  ["subtract", "Subtract (A - B)"],
  ["intersect", "Intersect (A n B)"],
];

function proj(x, y, z, yaw, pitch, scale, cx, cy) {
  const cyaw = Math.cos(yaw), syaw = Math.sin(yaw);
  const cp = Math.cos(pitch), sp = Math.sin(pitch);
  const rx = x * cyaw - z * syaw;
  const rz = x * syaw + z * cyaw;
  const ry = y * cp - rz * sp;
  const depth = y * sp + rz * cp;
  return [cx + rx * scale, cy - ry * scale, depth];
}

export function mount(root, { FastVoxelLab }) {
  let lab = new FastVoxelLab("subtract", "sphere", "box", 0);
  let falling = false;
  let accum = 0;
  let yaw = 0.65, pitch = 0.42;
  let dragging = false, lx = 0, ly = 0;

  const opPick = choice(root, "Boolean operation", OPS, "subtract", () => rebuild());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Rotatable 3D 16x16x16 voxel sculpture supporting CSG booleans, smoothing passes, and gravity collapse.",
    "square",
  );
  canvas.style.cursor = "grab";
  const say = caption(right);
  const stats = readouts(right, {
    solid: "Solid voxels",
    surface: "Exposed surface",
  });
  const bar = controls(right);
  const shapeA = bar.select(
    "Shape A",
    [["sphere", "Sphere"], ["box", "Box"], ["cylinder", "Cylinder"], ["torus", "Torus"]],
    "sphere",
    () => rebuild(),
  );
  const shapeB = bar.select(
    "Shape B",
    [["box", "Box"], ["sphere", "Sphere"], ["cylinder", "Cylinder"], ["torus", "Torus"]],
    "box",
    () => rebuild(),
  );
  const smooth = bar.slider("Smoothing passes", { min: 0, max: 3, value: 0 }, () => rebuild());
  const fallBtn = bar.button("Drop / collapse", () => {
    falling = !falling;
    fallBtn.textContent = falling ? "Stop drop" : "Drop / collapse";
  });
  bar.button("Rebuild", () => rebuild());

  const view = new View(canvas, { flat: true });
  let state = JSON.parse(lab.surfaceJson());

  canvas.addEventListener("pointerdown", (e) => {
    dragging = true; lx = e.clientX; ly = e.clientY;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    yaw += (e.clientX - lx) * 0.012;
    pitch = Math.max(-1.1, Math.min(1.1, pitch + (e.clientY - ly) * 0.01));
    lx = e.clientX; ly = e.clientY;
    draw();
  });
  canvas.addEventListener("pointerup", () => { dragging = false; });

  function rebuild() {
    falling = false;
    fallBtn.textContent = "Drop / collapse";
    lab.rebuild(opPick.value, shapeA.value, shapeB.value, smooth.value);
    state = JSON.parse(lab.surfaceJson());
    stats.set({ solid: String(state.solid), surface: String(state.surface) });
    draw();
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const scale = Math.min(w, ht) * 0.044;
    const cx = w * 0.5;
    const cy = ht * 0.53;
    const half = state.size * 0.5 - 0.5;
    const projected = state.voxels.map(([x, y, z]) => {
      const p = proj(x - half, y - half, z - half, yaw, pitch, scale, cx, cy);
      return [p[0], p[1], p[2], y];
    });
    projected.sort((a, b) => a[2] - b[2]);

    const side = Math.max(4, scale * 0.92);
    projected.forEach(([sx, sy, , y]) => {
      const shade = 0.42 + (y / state.size) * 0.52;
      const r = Math.round(28 + 45 * shade);
      const g = Math.round(115 + 95 * shade);
      const b = Math.round(180 + 60 * shade);
      c.fillStyle = `rgb(${r},${g},${b})`;
      c.fillRect(sx - side * 0.5, sy - side * 0.5, side, side);
      c.strokeStyle = "rgba(15,23,42,0.22)";
      c.lineWidth = 0.7;
      c.strokeRect(sx - side * 0.5, sy - side * 0.5, side, side);
    });
  }

  say("Only exposed surface voxels are drawn. Try Subtract with Sphere and Box, increase Smoothing passes, or click Drop / collapse.");
  stats.set({ solid: String(state.solid), surface: String(state.surface) });
  draw();
  return {
    redraw: draw,
    frame(dt) {
      if (falling) {
        accum += dt || 1 / 60;
        if (accum > 0.14) {
          accum = 0;
          const moved = lab.collapseStep();
          state = JSON.parse(lab.surfaceJson());
          stats.set({ solid: String(state.solid), surface: String(state.surface) });
          draw();
          if (moved === 0) {
            falling = false;
            fallBtn.textContent = "Drop / collapse";
          }
        }
      } else if (view.dirty) {
        draw();
      }
    },
  };
}
