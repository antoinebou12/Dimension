// High-DPI 2D/3D Canvas viewport supporting rigid bodies, fluid water droplets, deformable
// thin soft sheets, spring coils, articulated rods, interactive Cut laser, and weighted Graph overlay.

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
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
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
  constructor(canvas, { onSelect, onCut, onGraphClick } = {}) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.onSelect = onSelect;
    this.onCut = onCut;
    this.onGraphClick = onGraphClick;
    this.mode = "3d";
    this.tool = "select";
    this.camera = { yaw: 0.52, pitch: 0.36, distance: 8.8, target: [0.0, 1.15, 0.0] };
    this.ortho = { cx: 0, cy: 1.5, zoom: 76 };
    this.meshCache = new Map();
    this.lastPicked = [];
    this.lastGraphVerts = [];
    this.cutLine = null;
    this.selectedGraphVert = null;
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

  screenToWorldPlane(px, py) {
    if (this.mode === "2d") {
      return [
        this.ortho.cx + (px - this.width * 0.5) / this.ortho.zoom,
        this.ortho.cy - (py - this.height * 0.5) / this.ortho.zoom,
        0,
      ];
    }
    const cam = this.basis();
    const focal = Math.min(this.width, this.height) * 0.92;
    const nx = (px - this.width * 0.5) / focal;
    const ny = -(py - this.height * 0.5) / focal;
    const dir = normalize([
      cam.forward[0] + cam.right[0] * nx + cam.up[0] * ny,
      cam.forward[1] + cam.right[1] * nx + cam.up[1] * ny,
      cam.forward[2] + cam.right[2] * nx + cam.up[2] * ny,
    ]);
    // Intersect ray with z = 0 plane (fallback to distance 6 if parallel).
    const t = Math.abs(dir[2]) > 1e-4 ? -cam.eye[2] / dir[2] : 6.0;
    const dist = t > 0.2 ? t : 6.0;
    return [cam.eye[0] + dir[0] * dist, cam.eye[1] + dir[1] * dist, cam.eye[2] + dir[2] * dist];
  }

  bindInput() {
    let dragging = false;
    let moved = false;
    let lastX = 0;
    let lastY = 0;
    let panMode = false;

    this.canvas.addEventListener("pointerdown", (e) => {
      const rect = this.canvas.getBoundingClientRect();
      const px = e.clientX - rect.left;
      const py = e.clientY - rect.top;
      dragging = true;
      moved = false;
      panMode = e.shiftKey || e.button === 2;
      lastX = e.clientX;
      lastY = e.clientY;
      this.canvas.setPointerCapture?.(e.pointerId);

      if (this.tool === "cut") {
        this.cutLine = { x0: px, y0: py, x1: px, y1: py };
      } else if (this.tool === "graph") {
        const hitVert = this.pickGraphVertex(px, py);
        const world = this.screenToWorldPlane(px, py);
        this.onGraphClick?.(world[0], world[1], hitVert);
        dragging = false;
      }
    });
    this.canvas.addEventListener("contextmenu", (e) => e.preventDefault());
    this.canvas.addEventListener("pointermove", (e) => {
      if (!dragging) return;
      const rect = this.canvas.getBoundingClientRect();
      if (this.tool === "cut" && this.cutLine) {
        this.cutLine.x1 = e.clientX - rect.left;
        this.cutLine.y1 = e.clientY - rect.top;
        return;
      }
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      if (Math.hypot(dx, dy) > 2) moved = true;
      lastX = e.clientX;
      lastY = e.clientY;
      if (this.mode === "2d") {
        this.ortho.cx -= dx / this.ortho.zoom;
        this.ortho.cy += dy / this.ortho.zoom;
      } else if (panMode || e.shiftKey) {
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
      if (this.tool === "cut" && this.cutLine) {
        const line = this.cutLine;
        this.cutLine = null;
        if (Math.hypot(line.x1 - line.x0, line.y1 - line.y0) > 12) {
          const p0 = this.screenToWorldPlane(line.x0, line.y0);
          const p1 = this.screenToWorldPlane(line.x1, line.y1);
          const mid = [0.5 * (p0[0] + p1[0]), 0.5 * (p0[1] + p1[1]), 0.5 * (p0[2] + p1[2])];
          const tangent = [p1[0] - p0[0], p1[1] - p0[1], 0];
          const normal = normalize([-tangent[1], tangent[0], 0]);
          this.onCut?.(mid, normal);
        }
        return;
      }
      if (!moved && this.onSelect) {
        const rect = this.canvas.getBoundingClientRect();
        const hit = this.pick(e.clientX - rect.left, e.clientY - rect.top);
        if (hit !== null) this.onSelect(hit);
      }
    };
    this.canvas.addEventListener("pointerup", finish);
    this.canvas.addEventListener("pointercancel", finish);
    this.canvas.addEventListener("wheel", (e) => {
      e.preventDefault();
      if (this.mode === "2d") {
        this.ortho.zoom = Math.max(24, Math.min(220, this.ortho.zoom * (1 - e.deltaY * 0.0012)));
      } else {
        this.camera.distance = Math.max(2.2, Math.min(28, this.camera.distance * (1 + e.deltaY * 0.001)));
      }
    }, { passive: false });
  }

  basis() {
    if (this.mode === "2d") {
      return {
        eye: [this.ortho.cx, this.ortho.cy, 10],
        forward: [0, 0, -1],
        right: [1, 0, 0],
        up: [0, 1, 0],
      };
    }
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
    if (this.mode === "2d") {
      return {
        x: this.width * 0.5 + (p[0] - this.ortho.cx) * this.ortho.zoom,
        y: this.height * 0.5 - (p[1] - this.ortho.cy) * this.ortho.zoom,
        z: 10 - p[2],
      };
    }
    const rel = [p[0] - cam.eye[0], p[1] - cam.eye[1], p[2] - cam.eye[2]];
    const z = dot(rel, cam.forward);
    if (z <= 0.12) return null;
    return {
      x: this.width * 0.5 + (dot(rel, cam.right) * focal) / z,
      y: this.height * 0.5 - (dot(rel, cam.up) * focal) / z,
      z,
    };
  }

  pick(px, py) {
    let best = null;
    let bestDist = Infinity;
    for (const item of this.lastPicked) {
      if (Math.hypot(px - item.x, py - item.y) <= item.r && item.z < bestDist) {
        best = item.id;
        bestDist = item.z;
      }
    }
    return best;
  }

  pickGraphVertex(px, py) {
    for (const v of this.lastGraphVerts) {
      if (Math.hypot(px - v.x, py - v.y) <= 18) return v.id;
    }
    return null;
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

  render(editor, bodyState, renderCfg, selectedId, extra = {}) {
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
    const lightDir = normalize([Math.cos(el) * Math.sin(az), Math.sin(el), Math.cos(el) * Math.cos(az)]);
    const ambient = renderCfg.ambient ?? 0.34;
    const algo = renderCfg.algorithm || "shaded";

    if (renderCfg.show_grid !== false) this.drawGrid(ctx, cam, focal, dark);
    if (renderCfg.show_axes !== false) this.drawAxes(ctx, cam, focal);

    const tris = [];
    const pickItems = [];
    const velArrows = [];
    const stride = 19;

    // 1. Rigid bodies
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
      if (kind === 0) continue;

      const centerP = this.project(pos, cam, focal);
      if (centerP) {
        const boundR = kind === 1 ? Math.hypot(a, b, c) : kind === 2 ? a : Math.max(a + b, 0.5);
        const radPx = this.mode === "2d" ? boundR * this.ortho.zoom : (boundR * focal) / centerP.z;
        pickItems.push({ id, x: centerP.x, y: centerP.y, z: centerP.z, r: Math.max(14, radPx) });
      }
      if (this.mode === "3d" && renderCfg.show_shadows !== false) {
        this.drawShadow(ctx, cam, focal, pos, kind, a, b, c, dark);
      }
      if (renderCfg.show_velocities || algo === "contacts") {
        if (Math.hypot(vel[0], vel[1], vel[2]) > 0.12) velArrows.push({ pos, vel });
      }

      let mesh;
      let scale = [1, 1, 1];
      if (kind === 1) { mesh = { verts: UNIT_CUBE_VERTS, faces: UNIT_CUBE_FACES }; scale = [a, b, c]; }
      else if (kind === 2) { mesh = SPHERE_MESH; scale = [a, a, a]; }
      else if (kind === 3) { mesh = CYL_MESH; scale = [a, 2 * (a + b), a]; }
      else if (kind === 4) { mesh = CYL_MESH; scale = [a, b, a]; }
      else { mesh = this.getMesh(editor, id); }

      const worldVerts = mesh.verts.map((v) => {
        const r = rotateQuat(q, [v[0] * scale[0], v[1] * scale[1], v[2] * scale[2]]);
        return [pos[0] + r[0], pos[1] + r[1], pos[2] + r[2]];
      });
      const isSelected = id === selectedId;
      const baseRgb = algo === "contacts" ? (sleeping ? [0.46, 0.56, 0.72] : [0.96, 0.45, 0.36]) : rgb;

      for (const face of mesh.faces) {
        if (face.length < 3) continue;
        const p0 = worldVerts[face[0]];
        const p1 = worldVerts[face[1]];
        const p2 = worldVerts[face[2]];
        if (!p0 || !p1 || !p2) continue;
        const n = normalize(cross(
          [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
          [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
        ));
        if (algo !== "wireframe" && dot(n, [cam.eye[0] - p0[0], cam.eye[1] - p0[1], cam.eye[2] - p0[2]]) < 0) continue;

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
        const ndl = Math.max(0, dot(n, lightDir));
        const fill = algo === "normals"
          ? shadeHex([n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5], 1.0)
          : algo === "flat"
            ? shadeHex(baseRgb, 0.42 + 0.68 * ndl)
            : shadeHex(baseRgb, (ambient * (0.75 + 0.25 * (0.5 + 0.5 * n[1])) + (1 - ambient) * ndl * 0.92) * (isSelected ? 1.1 : 1));
        tris.push({ pts, z: zSum / pts.length, fill, isSelected, algo });
      }
    }

    // 2. Thin / soft deformable sheet triangles
    const soft = extra.softSurfaces || [];
    for (let i = 0; i + 11 < soft.length; i += 12) {
      const p0 = [soft[i], soft[i + 1], soft[i + 2]];
      const p1 = [soft[i + 3], soft[i + 4], soft[i + 5]];
      const p2 = [soft[i + 6], soft[i + 7], soft[i + 8]];
      const rgb = [soft[i + 9], soft[i + 10], soft[i + 11]];
      const s0 = this.project(p0, cam, focal);
      const s1 = this.project(p1, cam, focal);
      const s2 = this.project(p2, cam, focal);
      if (!s0 || !s1 || !s2) continue;
      const n = normalize(cross(
        [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
        [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
      ));
      const ndl = Math.abs(dot(n, lightDir));
      const fill = algo === "normals"
        ? shadeHex([n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5], 1.0)
        : shadeHex(rgb, ambient + (1 - ambient) * ndl * 0.9);
      tris.push({ pts: [s0, s1, s2], z: (s0.z + s1.z + s2.z) / 3, fill, isSelected: false, algo });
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
        ctx.strokeStyle = tri.isSelected ? "#f97316" : (dark ? "rgba(0,0,0,0.18)" : "rgba(15,23,42,0.08)");
        ctx.lineWidth = tri.isSelected ? 1.3 : 0.5;
        ctx.stroke();
      }
    }

    // 3. Spring coils
    const springs = extra.springSegments || [];
    ctx.strokeStyle = dark ? "#e2e8f0" : "#334155";
    ctx.lineWidth = 2.0;
    for (let i = 0; i + 6 < springs.length; i += 7) {
      const a = this.project([springs[i], springs[i + 1], springs[i + 2]], cam, focal);
      const b = this.project([springs[i + 3], springs[i + 4], springs[i + 5]], cam, focal);
      if (!a || !b) continue;
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const len = Math.hypot(dx, dy) || 1;
      const nx = -dy / len;
      const ny = dx / len;
      const coils = 9;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      for (let k = 1; k < coils; k++) {
        const t = k / coils;
        const amp = k % 2 === 0 ? 7 : -7;
        ctx.lineTo(a.x + dx * t + nx * amp, a.y + dy * t + ny * amp);
      }
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    }

    // 4. Water fluid particles
    const water = extra.waterParticles || [];
    for (let i = 0; i + 3 < water.length; i += 4) {
      const sp = this.project([water[i], water[i + 1], water[i + 2]], cam, focal);
      if (!sp) continue;
      const r = this.mode === "2d" ? water[i + 3] * this.ortho.zoom : (water[i + 3] * focal) / sp.z;
      const rp = Math.max(3, Math.min(20, r));
      ctx.fillStyle = "rgba(14, 165, 233, 0.78)";
      ctx.beginPath();
      ctx.arc(sp.x, sp.y, rp, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = "rgba(255, 255, 255, 0.45)";
      ctx.beginPath();
      ctx.arc(sp.x - rp * 0.28, sp.y - rp * 0.28, rp * 0.28, 0, Math.PI * 2);
      ctx.fill();
    }

    // 5. Velocity arrows
    for (const arrow of velArrows) {
      const a = this.project(arrow.pos, cam, focal);
      const b = this.project([
        arrow.pos[0] + arrow.vel[0] * 0.28,
        arrow.pos[1] + arrow.vel[1] * 0.28,
        arrow.pos[2] + arrow.vel[2] * 0.28,
      ], cam, focal);
      if (a && b) {
        ctx.strokeStyle = "#ea580c";
        ctx.lineWidth = 2.2;
        ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
      }
    }

    // 6. Interactive weighted Graph overlay
    this.lastGraphVerts = [];
    if (extra.graph?.nodes?.length) {
      this.drawGraph(ctx, cam, focal, extra.graph, extra.graphResult, dark);
    }

    // 7. Cut laser line
    if (this.cutLine) {
      ctx.strokeStyle = "#f97316";
      ctx.lineWidth = 3;
      ctx.setLineDash([7, 5]);
      ctx.beginPath();
      ctx.moveTo(this.cutLine.x0, this.cutLine.y0);
      ctx.lineTo(this.cutLine.x1, this.cutLine.y1);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    this.lastPicked = pickItems;
  }

  drawGraph(ctx, cam, focal, graph, result, dark) {
    const pos = new Map();
    for (const v of graph.nodes) {
      const p = this.project([v.x, v.y, 0.08], cam, focal);
      if (p) {
        pos.set(v.id, p);
        this.lastGraphVerts.push({ id: v.id, x: p.x, y: p.y });
      }
    }
    const litEdges = new Set();
    for (const [u, v] of result?.highlight_edges || []) {
      litEdges.add(`${Math.min(u, v)}-${Math.max(u, v)}`);
    }
    const litNodes = new Set(result?.path || []);

    ctx.font = "600 11px system-ui, sans-serif";
    ctx.textAlign = "center";
    for (const e of graph.edges) {
      const a = pos.get(e.from);
      const b = pos.get(e.to);
      if (!a || !b) continue;
      const key = `${Math.min(e.from, e.to)}-${Math.max(e.from, e.to)}`;
      const isLit = litEdges.has(key);
      ctx.strokeStyle = isLit ? "#10b981" : (dark ? "#64748b" : "#94a3b8");
      ctx.lineWidth = isLit ? 4 : 2;
      ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
      const mx = (a.x + b.x) * 0.5;
      const my = (a.y + b.y) * 0.5;
      ctx.fillStyle = dark ? "#1e293b" : "#fff";
      ctx.fillRect(mx - 12, my - 8, 24, 15);
      ctx.fillStyle = isLit ? "#059669" : (dark ? "#e2e8f0" : "#334155");
      ctx.fillText(Number(e.weight).toFixed(1), mx, my + 3);
    }

    for (const v of graph.nodes) {
      const p = pos.get(v.id);
      if (!p) continue;
      const isStart = v.id === graph.start;
      const isGoal = v.id === graph.goal;
      const isSel = v.id === this.selectedGraphVert;
      const isLit = litNodes.has(v.id);
      ctx.fillStyle = isStart ? "#2563eb" : (isGoal ? "#ef4444" : (isLit ? "#10b981" : "#6366f1"));
      ctx.beginPath();
      ctx.arc(p.x, p.y, isSel ? 16 : 13, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = isSel ? "#f59e0b" : "#fff";
      ctx.lineWidth = isSel ? 3 : 2;
      ctx.stroke();
      ctx.fillStyle = "#fff";
      ctx.font = "700 12px system-ui, sans-serif";
      ctx.fillText(v.label, p.x, p.y + 4);
    }
    ctx.textAlign = "start";
  }

  drawGrid(ctx, cam, focal, dark) {
    ctx.strokeStyle = dark ? "rgba(148,163,184,0.18)" : "rgba(71,85,105,0.18)";
    ctx.lineWidth = 1;
    if (this.mode === "2d") {
      for (let i = -8; i <= 8; i++) {
        const v1 = this.project([i, -4, 0], cam, focal);
        const v2 = this.project([i, 8, 0], cam, focal);
        if (v1 && v2) { ctx.beginPath(); ctx.moveTo(v1.x, v1.y); ctx.lineTo(v2.x, v2.y); ctx.stroke(); }
        if (i >= -2 && i <= 8) {
          const h1 = this.project([-8, i, 0], cam, focal);
          const h2 = this.project([8, i, 0], cam, focal);
          if (h1 && h2) { ctx.beginPath(); ctx.moveTo(h1.x, h1.y); ctx.lineTo(h2.x, h2.y); ctx.stroke(); }
        }
      }
      // Solid floor line at y = 0
      const f1 = this.project([-8, 0, 0], cam, focal);
      const f2 = this.project([8, 0, 0], cam, focal);
      if (f1 && f2) {
        ctx.strokeStyle = dark ? "#94a3b8" : "#475569";
        ctx.lineWidth = 2;
        ctx.beginPath(); ctx.moveTo(f1.x, f1.y); ctx.lineTo(f2.x, f2.y); ctx.stroke();
      }
      return;
    }
    const range = 6;
    for (let i = -range; i <= range; i++) {
      const p1 = this.project([i, 0, -range], cam, focal);
      const p2 = this.project([i, 0, range], cam, focal);
      if (p1 && p2) { ctx.beginPath(); ctx.moveTo(p1.x, p1.y); ctx.lineTo(p2.x, p2.y); ctx.stroke(); }
      const q1 = this.project([-range, 0, i], cam, focal);
      const q2 = this.project([range, 0, i], cam, focal);
      if (q1 && q2) { ctx.beginPath(); ctx.moveTo(q1.x, q1.y); ctx.lineTo(q2.x, q2.y); ctx.stroke(); }
    }
  }

  drawAxes(ctx, cam, focal) {
    const o = this.project([0, 0.01, 0], cam, focal);
    if (!o) return;
    const axes = [[[1.3, 0.01, 0], "#ef4444"], [[0, 1.3, 0], "#22c55e"], [[0, 0.01, 1.3], "#3b82f6"]];
    ctx.lineWidth = 2;
    for (const [end, color] of axes) {
      const p = this.project(end, cam, focal);
      if (!p) continue;
      ctx.strokeStyle = color;
      ctx.beginPath(); ctx.moveTo(o.x, o.y); ctx.lineTo(p.x, p.y); ctx.stroke();
    }
  }

  drawShadow(ctx, cam, focal, pos, kind, a, b, c, dark) {
    if (pos[1] < -0.1) return;
    const s = this.project([pos[0], 0.005, pos[2]], cam, focal);
    if (!s) return;
    const base = kind === 1 ? Math.max(a, c) : a;
    const shrink = 1 / (1 + Math.max(0, pos[1]) * 0.25);
    const rx = Math.max(6, (base * 1.15 * shrink * focal) / s.z);
    ctx.fillStyle = dark ? "rgba(0,0,0,0.28)" : "rgba(15,23,42,0.14)";
    ctx.beginPath();
    ctx.ellipse(s.x, s.y, rx, rx * 0.48, 0, 0, Math.PI * 2);
    ctx.fill();
  }
}
