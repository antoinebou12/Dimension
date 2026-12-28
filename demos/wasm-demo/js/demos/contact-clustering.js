// Interactive 3D contact clustering demo.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["stepped-ledge", "Stepped ledge"],
  ["box-on-ramp", "Box on ramp"],
  ["curved-roller", "Curved roller"],
  ["corner-wedge", "Corner wedge"],
];
const PALETTE = ["#2563eb", "#ea580c", "#0d9488", "#9333ea", "#e11d48", "#ca8a04"];

function proj(p, yaw, pitch, scale, cx, cy) {
  const cyaw = Math.cos(yaw), syaw = Math.sin(yaw);
  const cp = Math.cos(pitch), sp = Math.sin(pitch);
  const rx = p[0] * cyaw - p[2] * syaw;
  const rz = p[0] * syaw + p[2] * cyaw;
  const ry = p[1] * cp - rz * sp;
  const depth = p[1] * sp + rz * cp;
  const k = 1 / (1 + depth * 0.14);
  return [cx + rx * scale * k, cy - ry * scale * k, depth];
}

export function mount(root, { clusterContactsJson }) {
  const pick = choice(root, "Contact scene", PRESETS, "stepped-ledge", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Raw contact points clustered into oriented patches. Drag to orbit.", "square");
  canvas.style.cursor = "grab";
  const say = caption(right);
  const stats = readouts(right, {
    raw: "Raw contacts",
    patches: "Clusters (patches)",
    area: "Total patch area",
  });
  const bar = controls(right);
  const dist = bar.slider("Max distance", { min: 20, max: 200, step: 5, value: 65, format: (v) => (v / 100).toFixed(2) + " m" }, () => update());
  const angle = bar.slider("Max normal angle", { min: 10, max: 140, step: 5, value: 30, format: (v) => `${v} deg` }, () => update());
  const showNormals = bar.toggle("Show normals", true, () => draw());

  const view = new View(canvas, { flat: true });
  let data = null;
  let yaw = 0.62, pitch = 0.42;
  let dragging = false, lx = 0, ly = 0;

  canvas.addEventListener("pointerdown", (e) => { dragging = true; lx = e.clientX; ly = e.clientY; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    yaw += (e.clientX - lx) * 0.012;
    pitch = Math.max(-1.1, Math.min(1.2, pitch + (e.clientY - ly) * 0.01));
    lx = e.clientX; ly = e.clientY;
    draw();
  });
  canvas.addEventListener("pointerup", () => { dragging = false; });

  function update() {
    data = JSON.parse(clusterContactsJson(pick.value, dist.value / 100, angle.value));
    const area = data.patches.reduce((s, p) => s + p.area, 0);
    stats.set({ raw: String(data.contacts.length), patches: String(data.patches.length), area: `${digits(area, 3)} m^2` });
    say(data.patches.length === 1
      ? "All hits merged into 1 cluster. Tighten the normal-cone angle to separate differently oriented faces."
      : "Each colored OBB shows one oriented contact patch with its averaged normal and tangent frame.");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const scale = Math.min(w, ht) * 0.36;
    const cx = w * 0.5, cy = ht * 0.54;

    // Ground grid.
    c.strokeStyle = colors.line;
    c.lineWidth = 0.9;
    c.beginPath();
    for (let g = -1.5; g <= 1.5; g += 0.5) {
      const a = proj([g, -0.5, -1.2], yaw, pitch, scale, cx, cy);
      const b = proj([g, -0.5, 1.2], yaw, pitch, scale, cx, cy);
      c.moveTo(a[0], a[1]); c.lineTo(b[0], b[1]);
      const d = proj([-1.5, -0.5, g * 0.8], yaw, pitch, scale, cx, cy);
      const e = proj([1.5, -0.5, g * 0.8], yaw, pitch, scale, cx, cy);
      c.moveTo(d[0], d[1]); c.lineTo(e[0], e[1]);
    }
    c.stroke();

    // Draw patch rectangles and member contacts.
    const memberPatch = new Array(data.contacts.length).fill(0);
    data.patches.forEach((p, pi) => {
      const col = PALETTE[pi % PALETTE.length];
      for (const m of p.members) memberPatch[m] = pi;
      const [hu, hv] = p.ext;
      const corners = [[-hu, -hv], [hu, -hv], [hu, hv], [-hu, hv]].map(([su, sv]) =>
        proj([
          p.c[0] + p.u[0] * su + p.v[0] * sv,
          p.c[1] + p.u[1] * su + p.v[1] * sv,
          p.c[2] + p.u[2] * su + p.v[2] * sv,
        ], yaw, pitch, scale, cx, cy),
      );
      c.beginPath();
      corners.forEach((pt, i) => (i === 0 ? c.moveTo(pt[0], pt[1]) : c.lineTo(pt[0], pt[1])));
      c.closePath();
      c.fillStyle = col + "28";
      c.fill();
      c.strokeStyle = col;
      c.lineWidth = 2;
      c.stroke();

      // Averaged patch normal arrow.
      const pc = proj(p.c, yaw, pitch, scale, cx, cy);
      const pn = proj([p.c[0] + p.n[0] * 0.55, p.c[1] + p.n[1] * 0.55, p.c[2] + p.n[2] * 0.55], yaw, pitch, scale, cx, cy);
      c.strokeStyle = col;
      c.lineWidth = 2.6;
      c.beginPath();
      c.moveTo(pc[0], pc[1]);
      c.lineTo(pn[0], pn[1]);
      c.stroke();
      c.beginPath();
      c.arc(pc[0], pc[1], 4.5, 0, Math.PI * 2);
      c.fillStyle = col;
      c.fill();
    });

    // Individual raw hits.
    data.contacts.forEach((pt, i) => {
      const col = PALETTE[memberPatch[i] % PALETTE.length];
      const s = proj(pt.p, yaw, pitch, scale, cx, cy);
      if (showNormals.checked) {
        const e = proj([pt.p[0] + pt.n[0] * 0.22, pt.p[1] + pt.n[1] * 0.22, pt.p[2] + pt.n[2] * 0.22], yaw, pitch, scale, cx, cy);
        c.strokeStyle = col + "99";
        c.lineWidth = 1.1;
        c.beginPath();
        c.moveTo(s[0], s[1]);
        c.lineTo(e[0], e[1]);
        c.stroke();
      }
      c.beginPath();
      c.arc(s[0], s[1], 3.8, 0, Math.PI * 2);
      c.fillStyle = col;
      c.fill();
      c.strokeStyle = "#fff";
      c.lineWidth = 0.9;
      c.stroke();
    });
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
