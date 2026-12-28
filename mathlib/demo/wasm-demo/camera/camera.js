/**
 * mathlib WASM demo: Interactive Camera 3D, frustum clipping, and depth precision.
 */
import {
  initLib, byId, showError, needBuild,
  bindExampleSelector, renderMatrix4x4Float, getCanvasThemeColors,
} from "../shared.js";

function mulMat4Vec4(m, x, y, z, w) {
  return [
    m[0] * x + m[4] * y + m[8] * z + m[12] * w,
    m[1] * x + m[5] * y + m[9] * z + m[13] * w,
    m[2] * x + m[6] * y + m[10] * z + m[14] * w,
    m[3] * x + m[7] * y + m[11] * z + m[15] * w,
  ];
}

function mulMat4(a, b) {
  const out = new Float32Array(16);
  for (let col = 0; col < 4; col++) {
    for (let row = 0; row < 4; row++) {
      let sum = 0;
      for (let k = 0; k < 4; k++) sum += a[k * 4 + row] * b[col * 4 + k];
      out[col * 4 + row] = sum;
    }
  }
  return out;
}

function buildScene() {
  const objects = [];
  // Floor grid lines
  const grid = [];
  for (let i = -4; i <= 4; i++) {
    grid.push([[i, 0, -4], [i, 0, 4]]);
    grid.push([[-4, 0, i], [4, 0, i]]);
  }
  objects.push({ name: "Grid", center: [0, 0, 0], radius: 4, edges: grid, kind: "grid" });

  // Unit cube at origin
  const cube = (cx, cy, cz, s) => {
    const v = [
      [cx - s, cy - s, cz - s], [cx + s, cy - s, cz - s],
      [cx + s, cy + s, cz - s], [cx - s, cy + s, cz - s],
      [cx - s, cy - s, cz + s], [cx + s, cy - s, cz + s],
      [cx + s, cy + s, cz + s], [cx - s, cy + s, cz + s],
    ];
    const idx = [[0,1],[1,2],[2,3],[3,0],[4,5],[5,6],[6,7],[7,4],[0,4],[1,5],[2,6],[3,7]];
    return idx.map(([a, b]) => [v[a], v[b]]);
  };
  objects.push({ name: "Center cube", center: [0, 0.7, 0], radius: 0.7, edges: cube(0, 0.7, 0, 0.7), kind: "solid" });
  objects.push({ name: "Near box", center: [-1.8, 0.45, 2.2], radius: 0.45, edges: cube(-1.8, 0.45, 2.2, 0.45), kind: "solid" });
  objects.push({ name: "Far tower", center: [2.1, 1.1, -3.0], radius: 0.6, edges: cube(2.1, 1.1, -3.0, 0.55), kind: "solid" });

  // Pyramid on the right
  const p = [[1.7, 0, 1.4], [2.7, 0, 1.4], [2.7, 0, 2.4], [1.7, 0, 2.4], [2.2, 1.3, 1.9]];
  objects.push({
    name: "Pyramid",
    center: [2.2, 0.5, 1.9],
    radius: 0.7,
    edges: [[0,1],[1,2],[2,3],[3,0],[0,4],[1,4],[2,4],[3,4]].map(([a, b]) => [p[a], p[b]]),
    kind: "solid",
  });

  // Distant beacon cube to demonstrate far clipping
  objects.push({ name: "Far beacon", center: [-2.4, 0.8, -5.5], radius: 0.55, edges: cube(-2.4, 0.8, -5.5, 0.55), kind: "solid" });

  return objects;
}

function classifyPoint(view, pt, near, far, fovY, aspect) {
  const v = mulMat4Vec4(view, pt[0], pt[1], pt[2], 1);
  const depth = -v[2];
  if (depth < near) return { depth, status: "near", vx: v[0], vy: v[1] };
  if (depth > far) return { depth, status: "far", vx: v[0], vy: v[1] };
  const h = depth * Math.tan(fovY / 2);
  const w = h * aspect;
  if (Math.abs(v[0]) > w || Math.abs(v[1]) > h) return { depth, status: "side", vx: v[0], vy: v[1] };
  return { depth, status: "in", vx: v[0], vy: v[1] };
}

function drawViewport3D(canvas, vp, view, objects, near, far, fovY, aspect) {
  const ctx = canvas.getContext("2d");
  const w = canvas.width;
  const h = canvas.height;
  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, w, h);

  // Subtle horizon/frame border
  ctx.strokeStyle = theme.stroke;
  ctx.globalAlpha = 0.2;
  ctx.strokeRect(12, 12, w - 24, h - 24);
  ctx.globalAlpha = 1;

  const project = (pt) => {
    const clip = mulMat4Vec4(vp, pt[0], pt[1], pt[2], 1);
    if (clip[3] <= 0.001) return null;
    const ndcX = clip[0] / clip[3];
    const ndcY = clip[1] / clip[3];
    const ndcZ = clip[2] / clip[3];
    if (ndcZ < -1.0 || ndcZ > 1.0) return null;
    return [w * 0.5 + ndcX * (w * 0.46), h * 0.5 - ndcY * (h * 0.46), ndcZ];
  };

  for (const obj of objects) {
    const cls = classifyPoint(view, obj.center, near, far, fovY, aspect);
    let color = theme.stroke;
    let lw = 1.6;
    if (obj.kind === "grid") {
      color = theme.stroke;
      ctx.globalAlpha = 0.16;
      lw = 1;
    } else {
      ctx.globalAlpha = cls.status === "in" ? 0.95 : 0.7;
      color = cls.status === "in" ? "#16a34a" : (cls.status === "near" || cls.status === "far" ? "#ea580c" : "#64748b");
      lw = 2.1;
    }
    ctx.strokeStyle = color;
    ctx.lineWidth = lw;
    ctx.beginPath();
    for (const [a, b] of obj.edges) {
      const pa = project(a);
      const pb = project(b);
      if (!pa || !pb) continue;
      ctx.moveTo(pa[0], pa[1]);
      ctx.lineTo(pb[0], pb[1]);
    }
    ctx.stroke();

    if (obj.kind !== "grid") {
      const pc = project(obj.center);
      if (pc) {
        ctx.globalAlpha = 1;
        ctx.font = "11px \"DM Sans\", system-ui, sans-serif";
        ctx.fillStyle = color;
        ctx.fillText(obj.name, pc[0] + 6, pc[1] - 4);
      }
    }
  }
  ctx.globalAlpha = 1;
}

function drawFrustumCanvas(ctx, width, height, view, objects, aspect, fovY, near, far) {
  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, width, height);

  const halfW = width / 2;
  const maxD = Math.max(far * 1.08, 12);

  // Two panes: Side (y-z) on left, Bird's-eye (x-z) on right
  const drawPane = (ox, paneW, title, axisIdx) => {
    const pad = 26;
    const plotW = paneW - 2 * pad;
    const plotH = height - 56;
    const cy = 34 + plotH / 2;
    const halfFov = axisIdx === 1 ? fovY / 2 : Math.atan(Math.tan(fovY / 2) * aspect);
    const hNear = near * Math.tan(halfFov);
    const hFar = far * Math.tan(halfFov);
    const scaleX = plotW / maxD;
    const maxH = Math.max(hFar, 3.5);
    const scaleY = (plotH * 0.45) / maxH;
    const xEye = ox + pad;
    const xNear = xEye + near * scaleX;
    const xFar = xEye + far * scaleX;

    ctx.fillStyle = theme.barPos;
    ctx.globalAlpha = 0.1;
    ctx.beginPath();
    ctx.moveTo(xNear, cy - hNear * scaleY);
    ctx.lineTo(xFar, cy - hFar * scaleY);
    ctx.lineTo(xFar, cy + hFar * scaleY);
    ctx.lineTo(xNear, cy + hNear * scaleY);
    ctx.closePath();
    ctx.fill();
    ctx.globalAlpha = 1;

    ctx.strokeStyle = theme.stroke;
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.moveTo(xEye, cy);
    ctx.lineTo(xFar, cy - hFar * scaleY);
    ctx.moveTo(xEye, cy);
    ctx.lineTo(xFar, cy + hFar * scaleY);
    ctx.moveTo(xNear, cy - hNear * scaleY);
    ctx.lineTo(xNear, cy + hNear * scaleY);
    ctx.moveTo(xFar, cy - hFar * scaleY);
    ctx.lineTo(xFar, cy + hFar * scaleY);
    ctx.stroke();

    // Eye dot
    ctx.fillStyle = theme.barPos;
    ctx.beginPath();
    ctx.arc(xEye, cy, 4.5, 0, Math.PI * 2);
    ctx.fill();

    // Scene objects plotted in camera view space
    for (const obj of objects) {
      if (obj.kind === "grid") continue;
      const cls = classifyPoint(view, obj.center, near, far, fovY, aspect);
      if (cls.depth < 0) continue;
      const px = xEye + Math.min(maxD, cls.depth) * scaleX;
      const coord = axisIdx === 1 ? cls.vy : cls.vx;
      const py = cy - Math.max(-maxH, Math.min(maxH, coord)) * scaleY;
      ctx.fillStyle = cls.status === "in" ? "#16a34a" : (cls.status === "near" || cls.status === "far" ? "#ea580c" : "#64748b");
      ctx.beginPath();
      ctx.arc(px, py, 4.5, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.font = "12px \"DM Sans\", system-ui, sans-serif";
    ctx.fillStyle = theme.stroke;
    ctx.fillText(title, ox + pad, 18);
    ctx.font = "11px \"DM Sans\", system-ui, sans-serif";
    ctx.fillStyle = theme.stroke;
    ctx.fillText("eye", xEye - 10, height - 10);
    const nLabelX = Math.max(xEye + 24, xNear - 12);
    ctx.fillText(`n=${near.toFixed(2)}`, nLabelX, height - 10);
    ctx.fillText(`f=${far.toFixed(1)}`, Math.min(ox + paneW - 42, Math.max(nLabelX + 46, xFar - 14)), height - 10);
  };

  drawPane(0, halfW, "Side view (y-z)", 1);
  ctx.strokeStyle = theme.stroke;
  ctx.globalAlpha = 0.2;
  ctx.beginPath();
  ctx.moveTo(halfW, 10);
  ctx.lineTo(halfW, height - 10);
  ctx.stroke();
  ctx.globalAlpha = 1;
  drawPane(halfW, halfW, "Bird's-eye (x-z)", 0);
}

try {
  const lib = await initLib();
  const { WasmCg } = lib;
  const scene = buildScene();

  const PRESETS = [
    { label: "Standard 16:9", fov: 45, near: 0.5, far: 18, aspect: 16 / 9, dist: 7.0, yaw: 0.55, pitch: 0.36, ty: 0.5 },
    { label: "Wide FPS", fov: 85, near: 0.25, far: 20, aspect: 16 / 9, dist: 5.5, yaw: 0.72, pitch: 0.24, ty: 0.6 },
    { label: "Telephoto", fov: 22, near: 1.0, far: 28, aspect: 4 / 3, dist: 12.5, yaw: 0.35, pitch: 0.32, ty: 0.6 },
    { label: "Near clip test", fov: 50, near: 3.8, far: 16, aspect: 1.6, dist: 5.2, yaw: 0.45, pitch: 0.25, ty: 0.5 },
    { label: "Far clip test", fov: 50, near: 0.5, far: 9.0, aspect: 1.6, dist: 6.2, yaw: 0.5, pitch: 0.3, ty: 0.5 },
  ];

  let yaw = PRESETS[0].yaw;
  let pitch = PRESETS[0].pitch;

  const fovEl = byId("cam-fov");
  const nearEl = byId("cam-near");
  const farEl = byId("cam-far");
  const distEl = byId("cam-dist");
  const tyEl = byId("cam-ty");
  const aspectEl = byId("cam-aspect");
  const canvas3d = byId("canvas-camera-3d");
  const canvasFrustum = byId("canvas-frustum");

  function updateCamera() {
    const fovDeg = Number(fovEl.value);
    const fovY = (fovDeg * Math.PI) / 180;
    const near = Number(nearEl.value);
    const far = Math.max(near + 0.5, Number(farEl.value));
    const dist = Number(distEl.value);
    const ty = Number(tyEl.value);
    const aspect = Number(aspectEl.value);

    byId("cam-fov-out").textContent = String(fovDeg);
    byId("cam-near-out").textContent = near.toFixed(2);
    byId("cam-far-out").textContent = far.toFixed(1);
    byId("cam-dist-out").textContent = dist.toFixed(1);
    byId("cam-ty-out").textContent = ty.toFixed(1);
    byId("cam-aspect-out").textContent = aspect.toFixed(2);

    const ex = dist * Math.cos(pitch) * Math.sin(yaw);
    const ey = ty + dist * Math.sin(pitch);
    const ez = dist * Math.cos(pitch) * Math.cos(yaw);

    const persp = WasmCg.newPerspective(aspect, fovY, near, far);
    const lookAt = WasmCg.lookAtRh(ex, ey, ez, 0, ty, 0, 0, 1, 0);
    const pArr = persp.toArray();
    const vArr = lookAt.toArray();
    const vp = mulMat4(pArr, vArr);

    drawViewport3D(canvas3d, vp, vArr, scene, near, far, fovY, aspect);
    drawFrustumCanvas(canvasFrustum.getContext("2d"), canvasFrustum.width, canvasFrustum.height, vArr, scene, aspect, fovY, near, far);

    // Depth precision readout (24-bit depth buffer)
    const ratio = far / near;
    const dzNear = (near * near) / (far * (1 / 16777216));
    const dMid = 0.5 * (near + far);
    const stepMid = (dMid * dMid * (far - near)) / (far * near * 16777216);
    const insideCount = scene.filter((o) => o.kind !== "grid" && classifyPoint(vArr, o.center, near, far, fovY, aspect).status === "in").length;
    const totalCount = scene.filter((o) => o.kind !== "grid").length;
    byId("camera-depth-info").innerHTML =
      `<strong>Depth precision (24-bit Z):</strong> ` +
      `far/near = <code>${ratio.toFixed(1)}×</code> · ` +
      `step at mid-distance (${dMid.toFixed(1)} m) = <code>${(stepMid * 1000).toFixed(4)} mm</code> · ` +
      `visible objects: <strong>${insideCount}/${totalCount}</strong>`;

    byId("out-camera").innerHTML =
      `<div class="camera-matrix-card"><h3>Perspective</h3><p class="camera-params">aspect ${aspect.toFixed(2)}, fov ${fovDeg}°, near ${near.toFixed(2)}, far ${far.toFixed(1)}</p>${renderMatrix4x4Float(pArr)}</div>` +
      `<div class="camera-matrix-card"><h3>Look-at (RH)</h3><p class="camera-params">eye (${ex.toFixed(1)}, ${ey.toFixed(1)}, ${ez.toFixed(1)}) → target (0, ${ty.toFixed(1)}, 0)</p>${renderMatrix4x4Float(vArr)}</div>`;
    void dzNear;
  }

  // Drag-to-orbit on 3D viewport
  let drag = null;
  canvas3d.addEventListener("pointerdown", (e) => {
    drag = [e.clientX, e.clientY];
    canvas3d.setPointerCapture(e.pointerId);
    canvas3d.style.cursor = "grabbing";
  });
  canvas3d.addEventListener("pointermove", (e) => {
    if (!drag) return;
    yaw -= (e.clientX - drag[0]) * 0.008;
    pitch = Math.max(-1.2, Math.min(1.2, pitch + (e.clientY - drag[1]) * 0.008));
    drag = [e.clientX, e.clientY];
    updateCamera();
  });
  const endDrag = () => { drag = null; canvas3d.style.cursor = "grab"; };
  canvas3d.addEventListener("pointerup", endDrag);
  canvas3d.addEventListener("pointercancel", endDrag);

  for (const el of [fovEl, nearEl, farEl, distEl, tyEl, aspectEl]) {
    el.addEventListener("input", updateCamera);
  }

  bindExampleSelector("camera-examples", PRESETS.map((p) => p.label), (i) => {
    const p = PRESETS[i];
    fovEl.value = p.fov;
    nearEl.value = p.near;
    farEl.value = p.far;
    aspectEl.value = p.aspect.toFixed(2);
    distEl.value = p.dist;
    tyEl.value = p.ty;
    yaw = p.yaw;
    pitch = p.pitch;
    updateCamera();
  });

  updateCamera();
} catch (e) {
  const out = byId("out-camera");
  if (out) { out.className = "error"; out.textContent = "Error: " + (e.message || String(e)); }
  showError((e.message || "").toLowerCase().includes("fetch") || (e.message || "").toLowerCase().includes("import") ? needBuild + "\n\n" : "" + (e.message || String(e)));
}
