// Interactive FDM slicer: 3D tilted part with cut plane + 2D toolpath + live G-code.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const PARTS = [
  ["arch", "Arch + keystone"],
  ["bracket", "Cantilever bracket"],
  ["cup", "Hollow cup (inverted)"],
  ["hollow-sphere", "Hollow sphere"],
];

const INFILLS = [
  ["gyroid", "Gyroid"],
  ["rectilinear", "Rectilinear"],
  ["grid", "Grid"],
  ["triangles", "Triangles"],
];

function project3d(x, y, z, yaw, pitch, scale, cx, cy) {
  const cyaw = Math.cos(yaw), syaw = Math.sin(yaw);
  const cp = Math.cos(pitch), sp = Math.sin(pitch);
  const rx = x * cyaw - y * syaw;
  const ry = x * syaw + y * cyaw;
  const py = ry * sp - z * cp;
  const depth = ry * cp + z * sp;
  const persp = 1 / (1 + depth * 0.008);
  return [cx + rx * scale * persp, cy + py * scale * persp, depth];
}

export function mount(root, { sliceFdmPreview }) {
  const partPick = choice(root, "Part", PARTS, "arch", () => update());
  const infillPick = choice(root, "Infill", INFILLS, "gyroid", () => update());

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const viewsRow = h("div", { class: "pair" });
  const canvas3d = stage(viewsRow, "3D tilted part with active horizontal slice plane. Drag to orbit.", "square");
  const canvas2d = stage(viewsRow, "2D FDM toolpath for the active layer showing walls, infill, overhangs and travels.", "square");
  canvas3d.style.cursor = "grab";
  left.append(viewsRow);

  const say = caption(right);
  const stats = readouts(right, {
    z: "Slice Z",
    walls: "Wall rings",
    area: "Solid area",
    extrude: "Extrusion",
    overhang: "Overhang",
  });
  const bar = controls(right);
  const layerSlider = bar.slider("Layer height", { min: 4, max: 96, value: 84, format: (v) => `${v}%` }, () => update());
  const wallsSlider = bar.slider("Perimeter walls", { min: 1, max: 4, value: 2 }, () => update());
  const densitySlider = bar.slider("Infill density", { min: 0, max: 70, step: 5, value: 30, format: (v) => `${v}%` }, () => update());
  const tiltX = bar.slider("Tilt X", { min: -45, max: 45, value: 0, format: (v) => `${v} deg` }, () => update());
  const tiltY = bar.slider("Tilt Y", { min: -45, max: 45, value: 0, format: (v) => `${v} deg` }, () => update());
  const showTravels = bar.toggle("Show travel moves", true, () => draw());
  const animate = bar.toggle("Animate nozzle", true);

  const gcodeBox = h("pre", { style: "margin-top:0.6rem;font-size:0.74rem;max-height:11.5rem;overflow:auto;" });
  right.append(gcodeBox);

  const view3d = new View(canvas3d, { flat: true });
  const view2d = new View(canvas2d, { flat: true });

  let data = null;
  let yaw = 0.65;
  let pitch = 0.45;
  let nozzleT = 0;

  let dragging = false;
  let lastX = 0;
  let lastY = 0;
  canvas3d.addEventListener("pointerdown", (e) => {
    dragging = true;
    lastX = e.clientX;
    lastY = e.clientY;
    canvas3d.setPointerCapture(e.pointerId);
  });
  canvas3d.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    yaw += (e.clientX - lastX) * 0.01;
    pitch = Math.max(-0.2, Math.min(1.35, pitch + (e.clientY - lastY) * 0.008));
    lastX = e.clientX;
    lastY = e.clientY;
    draw3d();
  });
  canvas3d.addEventListener("pointerup", () => { dragging = false; });

  function update() {
    try {
      const json = sliceFdmPreview(
        partPick.value,
        Number(tiltX.value),
        Number(tiltY.value),
        Number(layerSlider.value) / 100,
        Number(wallsSlider.value),
        infillPick.value,
        Number(densitySlider.value) / 100,
        45.0,
      );
      data = JSON.parse(json);
      stats.set({
        z: `${digits(data.z, 2)} mm`,
        walls: String(data.wall_rings),
        area: `${digits(data.area, 1)} mm^2`,
        extrude: `${digits(data.extrusion, 1)} mm`,
        overhang: `${digits(data.overhang, 1)} mm`,
      });
      gcodeBox.textContent = data.gcode.join("\n");
      say(
        data.overhang > 0.5
          ? "Red segments mark downward-facing overhangs steeper than 45 deg. Tilt the part or add supports."
          : "Blue = outer/inner walls, teal = clipped infill, dashed gray = non-extruding rapid travels.",
      );
      nozzleT = 0;
      draw();
    } catch (err) {
      say(String(err));
    }
  }

  function draw3d() {
    if (!data) return;
    const c = view3d.context;
    const w = view3d.width, ht = view3d.height;
    const pal = colors;
    view3d.clear();

    const midZ = data.max_z * 0.45;
    const span = Math.max(data.bounds_max[0] - data.bounds_min[0], data.bounds_max[1] - data.bounds_min[1], data.max_z, 32);
    const scale = (Math.min(w, ht) * 0.62) / span;
    const cx = w * 0.5, cy = ht * 0.56;

    // Build plate grid at z = 0.
    c.strokeStyle = pal.line;
    c.lineWidth = 1;
    c.beginPath();
    for (let g = -24; g <= 24; g += 8) {
      const a = project3d(g, -24, -midZ, yaw, pitch, scale, cx, cy);
      const b = project3d(g, 24, -midZ, yaw, pitch, scale, cx, cy);
      c.moveTo(a[0], a[1]); c.lineTo(b[0], b[1]);
      const d = project3d(-24, g, -midZ, yaw, pitch, scale, cx, cy);
      const e = project3d(24, g, -midZ, yaw, pitch, scale, cx, cy);
      c.moveTo(d[0], d[1]); c.lineTo(e[0], e[1]);
    }
    c.stroke();

    // Sort triangles painter-style by depth.
    const tris = [];
    const light = [0.42, -0.55, 0.72];
    for (const t of data.triangles) {
      const ax = t[0], ay = t[1], az = t[2] - midZ;
      const bx = t[3], by = t[4], bz = t[5] - midZ;
      const cx0 = t[6], cy0 = t[7], cz0 = t[8] - midZ;
      const ux = bx - ax, uy = by - ay, uz = bz - az;
      const vx = cx0 - ax, vy = cy0 - ay, vz = cz0 - az;
      let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
      const nl = Math.hypot(nx, ny, nz) || 1;
      nx /= nl; ny /= nl; nz /= nl;
      const pa = project3d(ax, ay, az, yaw, pitch, scale, cx, cy);
      const pb = project3d(bx, by, bz, yaw, pitch, scale, cx, cy);
      const pc = project3d(cx0, cy0, cz0, yaw, pitch, scale, cx, cy);
      const diff = Math.max(0.18, Math.min(1, 0.3 + 0.7 * Math.max(0, nx * light[0] + ny * light[1] + nz * light[2])));
      const below = (az + bz + cz0) / 3 + midZ <= data.z;
      tris.push({ pa, pb, pc, depth: (pa[2] + pb[2] + pc[2]) / 3, diff, below });
    }
    tris.sort((a, b) => b.depth - a.depth);
    for (const tr of tris) {
      c.beginPath();
      c.moveTo(tr.pa[0], tr.pa[1]);
      c.lineTo(tr.pb[0], tr.pb[1]);
      c.lineTo(tr.pc[0], tr.pc[1]);
      c.closePath();
      if (tr.below) {
        c.fillStyle = `rgba(37, 99, 235, ${0.32 + 0.55 * tr.diff})`;
        c.strokeStyle = "rgba(15, 23, 42, 0.14)";
      } else {
        c.fillStyle = `rgba(148, 163, 184, ${0.12 + 0.18 * tr.diff})`;
        c.strokeStyle = "rgba(100, 116, 139, 0.22)";
      }
      c.fill();
      c.lineWidth = 0.6;
      c.stroke();
    }

    // Active horizontal slice plane ring.
    const pz = data.z - midZ;
    const p0 = project3d(-22, -22, pz, yaw, pitch, scale, cx, cy);
    const p1 = project3d(22, -22, pz, yaw, pitch, scale, cx, cy);
    const p2 = project3d(22, 22, pz, yaw, pitch, scale, cx, cy);
    const p3 = project3d(-22, 22, pz, yaw, pitch, scale, cx, cy);
    c.beginPath();
    c.moveTo(p0[0], p0[1]); c.lineTo(p1[0], p1[1]); c.lineTo(p2[0], p2[1]); c.lineTo(p3[0], p3[1]);
    c.closePath();
    c.fillStyle = "rgba(249, 115, 22, 0.12)";
    c.fill();
    c.strokeStyle = "#f97316";
    c.lineWidth = 1.6;
    c.stroke();

    c.fillStyle = pal.ink;
    c.font = "600 11px system-ui, sans-serif";
    c.fillText(`3D view (Z = ${data.z.toFixed(1)} mm)`, 10, 18);
  }

  function draw2d() {
    if (!data) return;
    const c = view2d.context;
    const w = view2d.width, ht = view2d.height;
    const pal = colors;
    view2d.clear();

    const loX = data.bounds_min[0] - 4, hiX = data.bounds_max[0] + 4;
    const loY = data.bounds_min[1] - 4, hiY = data.bounds_max[1] + 4;
    const span = Math.max(hiX - loX, hiY - loY, 24);
    const midX = 0.5 * (loX + hiX), midY = 0.5 * (loY + hiY);
    const scale = (Math.min(w, ht) * 0.84) / span;
    const sx = (x) => w * 0.5 + (x - midX) * scale;
    const sy = (y) => ht * 0.5 - (y - midY) * scale;

    // Subtle millimeter grid.
    c.strokeStyle = pal.line;
    c.lineWidth = 0.8;
    c.beginPath();
    for (let g = -40; g <= 40; g += 5) {
      c.moveTo(sx(g), 0); c.lineTo(sx(g), ht);
      c.moveTo(0, sy(g)); c.lineTo(w, sy(g));
    }
    c.stroke();

    // Filled solid cross-section silhouette (even-odd handles holes cleanly).
    if (data.outer.length) {
      c.beginPath();
      for (const loop of data.outer) {
        if (!loop.pts.length) continue;
        c.moveTo(sx(loop.pts[0][0]), sy(loop.pts[0][1]));
        for (let i = 1; i < loop.pts.length; i++) c.lineTo(sx(loop.pts[i][0]), sy(loop.pts[i][1]));
        c.closePath();
      }
      c.fillStyle = "rgba(37, 99, 235, 0.11)";
      c.fill("evenodd");
    }

    // Travel moves.
    if (showTravels.checked && data.travels.length) {
      c.save();
      c.setLineDash([3, 3]);
      c.strokeStyle = "rgba(100, 116, 139, 0.45)";
      c.lineWidth = 1;
      c.beginPath();
      for (const s of data.travels) {
        c.moveTo(sx(s[0]), sy(s[1]));
        c.lineTo(sx(s[2]), sy(s[3]));
      }
      c.stroke();
      c.restore();
    }

    // Clipped infill segments.
    c.strokeStyle = "#0d9488";
    c.lineWidth = 1.6;
    c.lineCap = "round";
    c.beginPath();
    for (const s of data.infill) {
      c.moveTo(sx(s[0]), sy(s[1]));
      c.lineTo(sx(s[2]), sy(s[3]));
    }
    c.stroke();

    // Concentric walls (outer strongest blue, inner lighter sky).
    const wallColors = ["#2563eb", "#3b82f6", "#60a5fa", "#93c5fd"];
    for (let wi = 0; wi < data.walls.length; wi++) {
      c.strokeStyle = wallColors[wi % wallColors.length];
      c.lineWidth = wi === 0 ? 2.4 : 1.7;
      c.beginPath();
      for (const loop of data.walls[wi]) {
        if (!loop.pts.length) continue;
        c.moveTo(sx(loop.pts[0][0]), sy(loop.pts[0][1]));
        for (let i = 1; i < loop.pts.length; i++) c.lineTo(sx(loop.pts[i][0]), sy(loop.pts[i][1]));
        c.closePath();
      }
      c.stroke();
    }

    // Overhang warning segments.
    if (data.overhangs.length) {
      c.strokeStyle = "#ef4444";
      c.lineWidth = 3.0;
      c.beginPath();
      for (const s of data.overhangs) {
        c.moveTo(sx(s[0]), sy(s[1]));
        c.lineTo(sx(s[2]), sy(s[3]));
      }
      c.stroke();
    }

    // Animated printhead dot following outer wall or infill.
    if (animate.checked && data.walls.length && data.walls[0].length) {
      const loop = data.walls[0][0].pts;
      if (loop.length >= 2) {
        const idx = Math.floor(nozzleT * loop.length) % loop.length;
        const nxt = (idx + 1) % loop.length;
        const frac = (nozzleT * loop.length) % 1;
        const px = loop[idx][0] + (loop[nxt][0] - loop[idx][0]) * frac;
        const py = loop[idx][1] + (loop[nxt][1] - loop[idx][1]) * frac;
        c.beginPath();
        c.arc(sx(px), sy(py), 5.5, 0, Math.PI * 2);
        c.fillStyle = "#f97316";
        c.fill();
        c.strokeStyle = "#ffffff";
        c.lineWidth = 1.5;
        c.stroke();
      }
    }

    c.fillStyle = pal.ink;
    c.font = "600 11px system-ui, sans-serif";
    c.fillText("FDM layer toolpath (XY)", 10, 18);
  }

  function draw() {
    view3d.dirty = false;
    view2d.dirty = false;
    draw3d();
    draw2d();
  }

  update();

  return {
    redraw: draw,
    frame(dt) {
      if (view3d.dirty || view2d.dirty) draw();
      else if (animate.checked && data) {
        nozzleT = (nozzleT + dt * 0.22) % 1;
        draw2d();
      }
    },
  };
}
