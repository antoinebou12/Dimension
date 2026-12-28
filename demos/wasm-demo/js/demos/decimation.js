// Interactive QEM mesh simplification demo.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const SHAPES = [
  ["torus", "Torus"],
  ["bumpy-sphere", "Bumpy sphere"],
  ["icosphere", "Icosphere"],
];

function proj(x, y, z, yaw, pitch, scale, cx, cy) {
  const cyaw = Math.cos(yaw), syaw = Math.sin(yaw);
  const cp = Math.cos(pitch), sp = Math.sin(pitch);
  const rx = x * cyaw - z * syaw;
  const rz = x * syaw + z * cyaw;
  const ry = y * cp - rz * sp;
  const depth = y * sp + rz * cp;
  const p = 1 / (1 + depth * 0.22);
  return [cx + rx * scale * p, cy - ry * scale * p, depth];
}

export function mount(root, { decimateMeshJson }) {
  const pick = choice(root, "Shape", SHAPES, "torus", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Simplified 3D triangle mesh. Drag to orbit.", "square");
  canvas.style.cursor = "grab";
  const say = caption(right);
  const stats = readouts(right, {
    tris: "Triangles",
    verts: "Vertices",
    collapses: "Collapses",
    err: "Total QEM error",
  });
  const bar = controls(right);
  const target = bar.slider("Keep triangles", { min: 10, max: 100, step: 5, value: 45, format: (v) => `${v}%` }, () => update());
  const wire = bar.toggle("Show wireframe", true, () => draw());

  const view = new View(canvas, { flat: true });
  let data = null;
  let yaw = 0.55;
  let pitch = 0.48;
  let dragging = false, lx = 0, ly = 0;

  canvas.addEventListener("pointerdown", (e) => { dragging = true; lx = e.clientX; ly = e.clientY; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    yaw += (e.clientX - lx) * 0.012;
    pitch = Math.max(-1.2, Math.min(1.2, pitch + (e.clientY - ly) * 0.012));
    lx = e.clientX; ly = e.clientY;
    draw();
  });
  canvas.addEventListener("pointerup", () => { dragging = false; });

  function update() {
    data = JSON.parse(decimateMeshJson(pick.value, target.value / 100));
    stats.set({
      tris: `${data.tris} / ${data.orig_tris}`,
      verts: `${data.verts} / ${data.orig_verts}`,
      collapses: String(data.collapses),
      err: digits(data.total_err, 3),
    });
    say("Each edge collapse places the merged vertex to minimize squared plane distance error while blocking triangle flips.");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const scale = Math.min(w, ht) * 0.34;
    const cx = w * 0.5, cy = ht * 0.52;
    const light = [0.45, 0.72, 0.52];

    const faces = [];
    for (const t of data.triangles) {
      const ux = t[3] - t[0], uy = t[4] - t[1], uz = t[5] - t[2];
      const vx = t[6] - t[0], vy = t[7] - t[1], vz = t[8] - t[2];
      let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
      const nl = Math.hypot(nx, ny, nz) || 1;
      nx /= nl; ny /= nl; nz /= nl;
      const pa = proj(t[0], t[1], t[2], yaw, pitch, scale, cx, cy);
      const pb = proj(t[3], t[4], t[5], yaw, pitch, scale, cx, cy);
      const pc = proj(t[6], t[7], t[8], yaw, pitch, scale, cx, cy);
      const diff = Math.max(0.18, Math.min(1, 0.25 + 0.75 * Math.abs(nx * light[0] + ny * light[1] + nz * light[2])));
      faces.push({ pa, pb, pc, depth: (pa[2] + pb[2] + pc[2]) / 3, diff });
    }
    faces.sort((a, b) => b.depth - a.depth);
    for (const f of faces) {
      c.beginPath();
      c.moveTo(f.pa[0], f.pa[1]);
      c.lineTo(f.pb[0], f.pb[1]);
      c.lineTo(f.pc[0], f.pc[1]);
      c.closePath();
      const b = Math.round(70 + 145 * f.diff);
      c.fillStyle = `rgb(${Math.round(b * 0.42)}, ${Math.round(b * 0.68)}, ${Math.min(255, b + 28)})`;
      c.fill();
      if (wire.checked) {
        c.strokeStyle = "rgba(15, 23, 42, 0.35)";
        c.lineWidth = 0.75;
        c.stroke();
      }
    }
    c.fillStyle = colors.ink;
    c.font = "600 11px system-ui, sans-serif";
    c.fillText(`${data.tris} tris (${Math.round((data.tris / data.orig_tris) * 100)}%)`, 10, 18);
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
