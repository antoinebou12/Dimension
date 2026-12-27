// Lightweight high-DPI Canvas2D 3D viewport with orbit/pan/zoom, ray picking,
// shadows, velocity arrows, and 5 shading algorithms (shaded, flat, wireframe, normals, contacts).

const UNIT_CUBE_VERTS = [
  [-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1],
  [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1],
];
const UNIT_CUBE_FACES = [
  [0, 3, 2, 1], [4, 5, 6, 7],
  [0, 1, 5, 4], [2, 3, 7, 6],
  [0, 4, 7, 3], [1, 2, 6, 5],
];

function normalize(v) {
  const len = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / len, v[1] / len, v[2] / len];
}

function cross(a, b) {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

function dot(a, b) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function rotateQuat(q, v) {
  const [w, x, y, z] = q;
  const ix = w * v[0] + y * v[2] - z * v[1];
  const iy = w * v[1] + z * v[0] - x * v[2];
  const iz = w * v[2] + x * v[1] - y * v[0];
  const iw = -x * v[0] - y * v[1] - z * v[2];
  return [
    ix * w + iw * -x + iy * -z - iz * -y,
    iy * w + iw * -y + iz * -x - ix * -z,
    iz * w + iw * -z + ix * -y - iy * -x,
  ];
}

function makeSphereMesh(latBands = 8, lonBands = 12) {
  const verts = [];
  const faces = [];
  for (let lat = 0; lat <= latBands; lat++) {
    const theta = (lat * Math.PI) / latBands;
    const sinT = Math.sin(theta);
    const cosT = Math.cos(theta);
    for (let lon = 0; lon <= lonBands; lon++) {
      const phi = (lon * 2 * Math.PI) / lonBands;
      verts.push([Math.cos(phi) * sinT, cosT, Math.sin(phi) * sinT]);
    }
  }
  const stride = lonBands + 1;
  for (let lat = 0; lat < latBands; lat++) {
    for (let lon = 0; lon < lonBands; lon++) {
      const a = lat * stride + lon;
      const b = a + stride;
      if (lat > 0) faces.push([a, a + 1, b]);
      if (lat < latBands - 1) faces.push([a + 1, b + 1, b]);
    }
  }
  return { verts, faces };
}

function makeCylinderMesh(segs = 14) {
  const verts = [];
  const faces = [];
  for (let i = 0; i < segs; i++) {
    const a = (i * 2 * Math.PI) / segs;
    const c = Math.cos(a);
    const s = Math.sin(a);
    verts.push([c, -0.5, s]);
    verts.push([c, 0.5, s]);
  }
  const botCenter = verts.length;
  verts.push([0, -0.5, 0]);
  const topCenter = verts.length;
  verts.push([0, 0.5, 0]);
  for (let i = 0; i < segs; i++) {
    const next = (i + 1) % segs;
    const b0 = i * 2;
    const t0 = i * 2 + 1;
    const b1 = next * 2;
    const t1 = next * 2 + 1;
    faces.push([b0, t0, t1, b1]);
    faces.push([botCenter, b0, b1]);
    faces.push([topCenter, t1, t0]);
  }
  return { verts, faces };
}

const SPHERE_MESH = makeSphereMesh(8, 12);
const CYL_MESH = makeCylinderMesh(14);

function shadeHex(rgb, factor) {
  const r = Math.max(0, Math.min(255, Math.round(rgb[0] * 255 * factor)));
  const g = Math.max(0, Math.min(255, Math.round(rgb[1] * 255 * factor)));
  const b = Math.max(0, Math.min(255, Math.round(rgb[2] * 255 * factor)));
  return `rgb(${r},${g},${b})`;
}

export class Viewport3D {
  constructor(canvas, { onSelect } = {}) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.onSelect = onSelect;
    this.camera = { yaw: 0.52, pitch: 0.36, distance: 8.8, target: [0.0, 1.15, 0.0] };
    this.meshCache = new Map();
    this.lastPicked = [];
    this.width = 640;
    this.height = 480;
    this.bindInput();
    this.resize();
  }

  resize() {
    const rect = this.canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(120, Math.round(rect.width || 640));
    const h = Math.max(120, Math.round(rect.height || 480));
    if (this.canvas.width !== Math.round(w * dpr) || this.canvas.height !== Math.round(h * dpr)) {
      this.canvas.width = Math.round(w * dpr);
      this.canvas.height = Math.round(h * dpr);
    }
    this.width = w;
    this.height = h;
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  bindInput() {
    let dragging = false;
    let moved = false;
    let lastX = 0;
    let lastY = 0;
    let panMode = false;

    this.canvas.addEventListener("pointerdown", (e) => {
      dragging = true;
      moved = false;
      panMode = e.shiftKey || e.button === 2;
      lastX = e.clientX;
      lastY = e.clientY;
      this.canvas.setPointerCapture?.(e.pointerId);
    });
    this.canvas.addEventListener("contextmenu", (e) => e.preventDefault());
    this.canvas.addEventListener("pointermove", (e) => {
      if (!dragging) return;
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      if (Math.hypot(dx, dy) > 2) moved = true;
      lastX = e.clientX;
      lastY = e.clientY;
      if (panMode || e.shiftKey) {
        const s = this.camera.distance * 0.002;
        const { right, up } = this.basis();
        for (let k = 0; k < 3; k++) {
          this.camera.target[k] += (-dx * right[k] + dy * up[k]) * s;
        }
      } else {
        this.camera.yaw -= dx * 0.008;
        this.camera.pitch = Math.max(-1.25, Math.min(1.42, this.camera.pitch + dy * 0.008));
      }
    });
    const finish = (e) => {
      if (!dragging) return;
      dragging = false;
      if (!moved && this.onSelect) {
        const rect = this.canvas.getBoundingClientRect();
        const px = e.clientX - rect.left;
        const py = e.clientY - rect.top;
        const hit = this.pick(px, py);
        if (hit !== null) this.onSelect(hit);
      }
    };
    this.canvas.addEventListener("pointerup", finish);
    this.canvas.addEventListener("pointercancel", finish);
    this.canvas.addEventListener("wheel", (e) => {
      e.preventDefault();
      this.camera.distance = Math.max(2.2, Math.min(28, this.camera.distance * (1 + e.deltaY * 0.001)));
    }, { passive: false });
  }

  basis() {
    const { yaw, pitch, distance, target } = this.camera;
    const cp = Math.cos(pitch);
    const eye = [
      target[0] + distance * cp * Math.sin(yaw),
      target[1] + distance * Math.sin(pitch),
      target[2] + distance * cp * Math.cos(yaw),
    ];
    const forward = normalize([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
    const right = normalize(cross(forward, [0, 1, 0]));
    const up = cross(right, forward);
    return { eye, forward, right, up };
  }

  project(p, cam, focal) {
    const rel = [p[0] - cam.eye[0], p[1] - cam.eye[1], p[2] - cam.eye[2]];
    const z = dot(rel, cam.forward);
    if (z <= 0.12) return null;
    const x = dot(rel, cam.right);
    const y = dot(rel, cam.up);
    return {
      x: this.width * 0.5 + (x * focal) / z,
      y: this.height * 0.5 - (y * focal) / z,
      z,
    };
  }

  pick(px, py) {
    let best = null;
    let bestDist = Infinity;
    for (const item of this.lastPicked) {
      const d = Math.hypot(px - item.x, py - item.y);
      if (d <= item.r && item.z < bestDist) {
        best = item.id;
        bestDist = item.z;
      }
    }
    return best;
  }

  invalidateMesh(id) {
    this.meshCache.delete(id);
  }

  getMesh(editor, id) {
    if (this.meshCache.has(id)) return this.meshCache.get(id);
    const flatV = editor.meshVertices(id);
    const flatI = editor.meshIndices(id);
    const verts = [];
    for (let i = 0; i + 2 < flatV.length; i += 3) verts.push([flatV[i], flatV[i + 1], flatV[i + 2]]);
    const faces = [];
    for (let i = 0; i + 2 < flatI.length; i += 3) faces.push([flatI[i], flatI[i + 1], flatI[i + 2]]);
    const entry = { verts, faces };
    this.meshCache.set(id, entry);
    return entry;
  }

  render(editor, bodyState, renderCfg, selectedId) {
    this.resize();
    const ctx = this.ctx;
    const w = this.width;
    const h = this.height;
    const dark = document.documentElement.getAttribute("data-theme") === "dark";
    const bgTop = dark ? "#19202b" : (renderCfg.background || "#eef3f9");
    const bgBot = dark ? "#242c3a" : "#dbe5f2";

    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, bgTop);
    grad.addColorStop(1, bgBot);
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    const cam = this.basis();
    const focal = Math.min(w, h) * 0.92;
    const az = ((renderCfg.light_azimuth_deg ?? 42) * Math.PI) / 180;
    const el = ((renderCfg.light_elevation_deg ?? 56) * Math.PI) / 180;
    const lightDir = normalize([
      Math.cos(el) * Math.sin(az),
      Math.sin(el),
      Math.cos(el) * Math.cos(az),
    ]);
    const ambient = renderCfg.ambient ?? 0.34;
    const algo = renderCfg.algorithm || "shaded";

    if (renderCfg.show_grid !== false) this.drawGrid(ctx, cam, focal, dark);
    if (renderCfg.show_axes !== false) this.drawAxes(ctx, cam, focal);

    const tris = [];
    const pickItems = [];
    const velArrows = [];
    const stride = 19;

    for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
      const id = bodyState[i];
      const kind = bodyState[i + 1];
      const pos = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
      const q = [bodyState[i + 5], bodyState[i + 6], bodyState[i + 7], bodyState[i + 8]];
      const a = bodyState[i + 9];
      const b = bodyState[i + 10];
      const c = bodyState[i + 11];
      const rgb = [bodyState[i + 12], bodyState[i + 13], bodyState[i + 14]];
      const sleeping = bodyState[i + 15] > 0.5;
      const vel = [bodyState[i + 16], bodyState[i + 17], bodyState[i + 18]];
      if (kind === 0) continue; // ground plane drawn via grid

      const centerP = this.project(pos, cam, focal);
      if (centerP) {
        const boundR = kind === 1 ? Math.hypot(a, b, c) : kind === 2 ? a : Math.max(a + b, 0.55);
        pickItems.push({ id, x: centerP.x, y: centerP.y, z: centerP.z, r: Math.max(14, (boundR * focal) / centerP.z) });
      }

      if (renderCfg.show_shadows !== false) {
        this.drawShadow(ctx, cam, focal, pos, kind, a, b, c, dark);
      }
      if (renderCfg.show_velocities || algo === "contacts") {
        const speed = Math.hypot(vel[0], vel[1], vel[2]);
        if (speed > 0.12) velArrows.push({ pos, vel });
      }

      let mesh;
      let scale = [1, 1, 1];
      if (kind === 1) {
        mesh = { verts: UNIT_CUBE_VERTS, faces: UNIT_CUBE_FACES };
        scale = [a, b, c];
      } else if (kind === 2) {
        mesh = SPHERE_MESH;
        scale = [a, a, a];
      } else if (kind === 3) {
        mesh = CYL_MESH;
        scale = [a, 2 * (a + b), a];
      } else if (kind === 4) {
        mesh = CYL_MESH;
        scale = [a, b, a];
      } else {
        mesh = this.getMesh(editor, id);
      }

      const worldVerts = mesh.verts.map((v) => {
        const r = rotateQuat(q, [v[0] * scale[0], v[1] * scale[1], v[2] * scale[2]]);
        return [pos[0] + r[0], pos[1] + r[1], pos[2] + r[2]];
      });
      const isSelected = id === selectedId;
      const baseRgb = algo === "contacts"
        ? (sleeping ? [0.46, 0.56, 0.72] : [0.96, 0.45, 0.36])
        : rgb;

      for (const face of mesh.faces) {
        if (face.length < 3) continue;
        const p0 = worldVerts[face[0]];
        const p1 = worldVerts[face[1]];
        const p2 = worldVerts[face[2]];
        if (!p0 || !p1 || !p2) continue;
        const e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        const e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        const n = normalize(cross(e1, e2));
        const viewVec = [cam.eye[0] - p0[0], cam.eye[1] - p0[1], cam.eye[2] - p0[2]];
        if (algo !== "wireframe" && dot(n, viewVec) < 0) continue;

        const pts = [];
        let zSum = 0;
        let visible = true;
        for (const idx of face) {
          const sp = this.project(worldVerts[idx], cam, focal);
          if (!sp) { visible = false; break; }
          pts.push(sp);
          zSum += sp.z;
        }
        if (!visible) continue;

        const zAvg = zSum / pts.length;
        const ndl = Math.max(0, dot(n, lightDir));
        let fill;
        if (algo === "normals") {
          fill = shadeHex([n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5], 1.0);
        } else if (algo === "flat") {
          fill = shadeHex(baseRgb, 0.42 + 0.68 * ndl);
        } else {
          const hemi = 0.5 + 0.5 * n[1];
          const lit = ambient * (0.75 + 0.25 * hemi) + (1 - ambient) * ndl * 0.92;
          fill = shadeHex(baseRgb, isSelected ? lit * 1.12 + 0.08 : lit);
        }
        tris.push({ pts, z: zAvg, fill, isSelected, algo });
      }
    }

    tris.sort((a, b) => b.z - a.z);
    for (const tri of tris) {
      ctx.beginPath();
      ctx.moveTo(tri.pts[0].x, tri.pts[0].y);
      for (let k = 1; k < tri.pts.length; k++) ctx.lineTo(tri.pts[k].x, tri.pts[k].y);
      ctx.closePath();
      if (tri.algo === "wireframe") {
        ctx.strokeStyle = tri.isSelected ? "#f97316" : (dark ? "#93c5fd" : "#1d4ed8");
        ctx.lineWidth = tri.isSelected ? 1.6 : 1.0;
        ctx.stroke();
      } else {
        ctx.fillStyle = tri.fill;
        ctx.fill();
        if (tri.isSelected) {
          ctx.strokeStyle = "#f97316";
          ctx.lineWidth = 1.2;
          ctx.stroke();
        } else {
          ctx.strokeStyle = dark ? "rgba(0,0,0,0.18)" : "rgba(15,23,42,0.08)";
          ctx.lineWidth = 0.5;
          ctx.stroke();
        }
      }
    }

    for (const arrow of velArrows) {
      const a = this.project(arrow.pos, cam, focal);
      const tip = [
        arrow.pos[0] + arrow.vel[0] * 0.28,
        arrow.pos[1] + arrow.vel[1] * 0.28,
        arrow.pos[2] + arrow.vel[2] * 0.28,
      ];
      const b = this.project(tip, cam, focal);
      if (a && b) {
        ctx.strokeStyle = "#ea580c";
        ctx.lineWidth = 2.2;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
      }
    }

    this.lastPicked = pickItems;
  }

  drawGrid(ctx, cam, focal, dark) {
    ctx.strokeStyle = dark ? "rgba(148,163,184,0.18)" : "rgba(71,85,105,0.18)";
    ctx.lineWidth = 1;
    const range = 6;
    for (let i = -range; i <= range; i++) {
      const p1 = this.project([i, 0, -range], cam, focal);
      const p2 = this.project([i, 0, range], cam, focal);
      if (p1 && p2) {
        ctx.beginPath(); ctx.moveTo(p1.x, p1.y); ctx.lineTo(p2.x, p2.y); ctx.stroke();
      }
      const q1 = this.project([-range, 0, i], cam, focal);
      const q2 = this.project([range, 0, i], cam, focal);
      if (q1 && q2) {
        ctx.beginPath(); ctx.moveTo(q1.x, q1.y); ctx.lineTo(q2.x, q2.y); ctx.stroke();
      }
    }
  }

  drawAxes(ctx, cam, focal) {
    const o = this.project([0, 0.01, 0], cam, focal);
    if (!o) return;
    const axes = [
      [[1.3, 0.01, 0], "#ef4444"],
      [[0, 1.3, 0], "#22c55e"],
      [[0, 0.01, 1.3], "#3b82f6"],
    ];
    ctx.lineWidth = 2;
    for (const [end, color] of axes) {
      const p = this.project(end, cam, focal);
      if (!p) continue;
      ctx.strokeStyle = color;
      ctx.beginPath();
      ctx.moveTo(o.x, o.y);
      ctx.lineTo(p.x, p.y);
      ctx.stroke();
    }
  }

  drawShadow(ctx, cam, focal, pos, kind, a, b, c, dark) {
    if (pos[1] < -0.1) return;
    const s = this.project([pos[0], 0.005, pos[2]], cam, focal);
    if (!s) return;
    const base = kind === 1 ? Math.max(a, c) : a;
    const shrink = 1 / (1 + Math.max(0, pos[1]) * 0.25);
    const rx = Math.max(6, (base * 1.15 * shrink * focal) / s.z);
    const ry = rx * 0.48;
    ctx.fillStyle = dark ? "rgba(0,0,0,0.28)" : "rgba(15,23,42,0.14)";
    ctx.beginPath();
    ctx.ellipse(s.x, s.y, rx, ry, 0, 0, Math.PI * 2);
    ctx.fill();
  }
}
