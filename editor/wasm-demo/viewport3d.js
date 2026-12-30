// Lightweight coordinator for Dimension Studio's switchable WebGPU / WebGL2 viewport,
// camera controls, picking, and 2D overlay canvas.
// Zero external dependencies; backend modules live under ./renderer/.

import {
  cross,
  hexToRgb,
  makeLookAt,
  makePerspectiveGl,
  makePerspectiveWebGpu,
  mulMat4,
  normalize,
} from "./renderer/math3d.js";
import { buildSceneGeometry, extractPointLights } from "./renderer/scene_builder.js";
import { WebGpuBackend } from "./renderer/webgpu_backend.js";
import { WebGl2Backend } from "./renderer/webgl2_backend.js";
import { drawOverlay3d, renderScene2d } from "./renderer/overlay2d.js";

export class Viewport3D {
  constructor(canvas, webgpuCanvas, overlayCanvas, callbacks = {}) {
    this.canvas = canvas;
    this.webgpuCanvas = webgpuCanvas;
    this.overlay = overlayCanvas;
    this.octx = overlayCanvas.getContext("2d");
    this.onSelect = callbacks.onSelect;
    this.onCut = callbacks.onCut;
    this.onDragStart = callbacks.onDragStart;
    this.onDragMove = callbacks.onDragMove;
    this.onDragEnd = callbacks.onDragEnd;
    this.onAddWaypoint = callbacks.onAddWaypoint;
    this.onBackendChange = callbacks.onBackendChange;

    this.mode = "3d";
    this.tool = "select";
    this.backendPreference = "auto";
    this.gpu = null;
    this.gpuTried = false;
    this.glBackend = null;
    this.activeTextureKind = "";
    this.cachedMaps = null;
    this.camera = { yaw: 0.54, pitch: 0.36, distance: 8.6, target: [0.0, 1.1, 0.0] };
    this.ortho = { cx: 0.0, cy: 1.6, zoom: 82 };
    this.meshCache = new Map();
    this.lastPicked = [];
    this.cutLine = null;
    this.lastVp = null;
    this.width = 800;
    this.height = 560;
    this.pw = 800;
    this.ph = 560;

    try {
      const gl = canvas.getContext("webgl2", { antialias: true, depth: true, preserveDrawingBuffer: true });
      if (gl) {
        this.glBackend = new WebGl2Backend(gl);
        this.backendName = "WebGL2";
        canvas.addEventListener("webglcontextlost", (e) => {
          e.preventDefault();
          console.warn("WebGL2 context lost; falling back to Canvas 2D");
          this.glBackend = null;
          this.backendName = "Canvas 2D";
          this.onBackendChange?.(this.backendName, Boolean(this.gpu && !this.gpu.failed));
        });
      }
    } catch {
      this.glBackend = null;
    }
    if (!this.glBackend) {
      this.backendName = "Canvas 2D";
    }

    this.bindInput();
    this.resize();
  }

  handleGpuError(msg) {
    console.warn("WebGPU fallback to WebGL2:", msg);
    this.gpu?.dispose?.();
    this.gpu = null;
    this.backendPreference = "webgl2";
    this.syncCanvasVisibility(false);
    this.backendName = this.glBackend ? "WebGL2" : "Canvas 2D";
    this.onBackendChange?.(this.backendName, false);
  }

  syncCanvasVisibility(useGpu) {
    if (this.webgpuCanvas) this.webgpuCanvas.hidden = !useGpu;
    if (this.canvas) this.canvas.hidden = useGpu;
  }

  async setBackendPreference(pref) {
    this.backendPreference = pref || "auto";
    if ((this.backendPreference === "auto" || this.backendPreference === "webgpu") && !this.gpuTried && this.webgpuCanvas) {
      this.gpuTried = true;
      const backend = await WebGpuBackend.tryCreate(this.webgpuCanvas, (msg) => this.handleGpuError(msg));
      if (backend) {
        this.gpu = backend;
        if (this.cachedMaps) {
          this.gpu.uploadProceduralMaps(this.cachedMaps.albedo, this.cachedMaps.bump, this.cachedMaps.size);
        }
      }
    }
    const useGpu = Boolean(this.gpu && !this.gpu.failed && this.backendPreference !== "webgl2" && this.mode === "3d");
    this.syncCanvasVisibility(useGpu);
    this.backendName = useGpu ? "WebGPU" : (this.glBackend ? "WebGL2" : "Canvas 2D");
    this.onBackendChange?.(this.backendName, Boolean(this.gpu && !this.gpu.failed));
  }

  syncProceduralTexture(kind, albedoBytes, bumpBytes, size) {
    if (!kind || kind === this.activeTextureKind) return;
    this.activeTextureKind = kind;
    this.cachedMaps = { albedo: albedoBytes, bump: bumpBytes, size };
    this.glBackend?.uploadProceduralMaps(albedoBytes, bumpBytes, size);
    if (this.gpu && !this.gpu.failed) {
      this.gpu.uploadProceduralMaps(albedoBytes, bumpBytes, size);
    }
  }

  resize() {
    const activeCanvas = (!this.webgpuCanvas?.hidden && this.webgpuCanvas) ? this.webgpuCanvas : this.canvas;
    const rect = (activeCanvas?.parentElement || this.canvas).getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(120, Math.round(rect.width || 800));
    const h = Math.max(120, Math.round(rect.height || 560));
    const pw = Math.round(w * dpr);
    const ph = Math.round(h * dpr);
    for (const c of [this.canvas, this.webgpuCanvas, this.overlay]) {
      if (c && (c.width !== pw || c.height !== ph)) {
        c.width = pw;
        c.height = ph;
      }
    }
    this.width = w;
    this.height = h;
    this.pw = pw;
    this.ph = ph;
    this.octx.setTransform(dpr, 0, 0, dpr, 0, 0);
    this.glBackend?.resize(pw, ph);
  }

  basis() {
    if (this.mode === "2d") {
      return { eye: [this.ortho.cx, this.ortho.cy, 12], forward: [0, 0, -1], right: [1, 0, 0], up: [0, 1, 0] };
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

  projectPoint(p, vp) {
    if (this.mode === "2d") {
      return {
        x: this.width * 0.5 + (p[0] - this.ortho.cx) * this.ortho.zoom,
        y: this.height * 0.5 - (p[1] - this.ortho.cy) * this.ortho.zoom,
        z: 12 - p[2],
      };
    }
    const clipX = vp[0] * p[0] + vp[4] * p[1] + vp[8] * p[2] + vp[12];
    const clipY = vp[1] * p[0] + vp[5] * p[1] + vp[9] * p[2] + vp[13];
    const clipZ = vp[2] * p[0] + vp[6] * p[1] + vp[10] * p[2] + vp[14];
    const clipW = vp[3] * p[0] + vp[7] * p[1] + vp[11] * p[2] + vp[15];
    if (clipW <= 0.12) return null;
    return {
      x: ((clipX / clipW) * 0.5 + 0.5) * this.width,
      y: (-(clipY / clipW) * 0.5 + 0.5) * this.height,
      z: clipZ / clipW,
      w: clipW,
    };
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
    const tanHalf = Math.tan(Math.PI / 8);
    const aspect = this.width / Math.max(1, this.height);
    const nx = ((px / this.width) * 2 - 1) * aspect * tanHalf;
    const ny = (1 - (py / this.height) * 2) * tanHalf;
    const dir = normalize([
      cam.forward[0] + cam.right[0] * nx + cam.up[0] * ny,
      cam.forward[1] + cam.right[1] * nx + cam.up[1] * ny,
      cam.forward[2] + cam.right[2] * nx + cam.up[2] * ny,
    ]);
    const t = Math.abs(dir[2]) > 1e-4 ? -cam.eye[2] / dir[2] : 6.0;
    const dist = t > 0.2 ? t : 6.0;
    return [cam.eye[0] + dir[0] * dist, cam.eye[1] + dir[1] * dist, cam.eye[2] + dir[2] * dist];
  }

  bindInput() {
    let dragging = false;
    let bodyGrabbed = false;
    let moved = false;
    let lastX = 0;
    let lastY = 0;
    let panMode = false;

    const attach = (target) => {
      if (!target) return;
      target.addEventListener("pointerdown", (e) => {
        const rect = target.getBoundingClientRect();
        const px = e.clientX - rect.left;
        const py = e.clientY - rect.top;
        dragging = true;
        bodyGrabbed = false;
        moved = false;
        panMode = e.shiftKey || e.button === 2;
        lastX = e.clientX;
        lastY = e.clientY;
        target.setPointerCapture?.(e.pointerId);

        if (this.tool === "cut") this.cutLine = { x0: px, y0: py, x1: px, y1: py };
        else if (this.tool === "path") this.onAddWaypoint?.(this.screenToWorldPlane(px, py));
        else if (this.tool === "drag") {
          const wp = this.screenToWorldPlane(px, py);
          bodyGrabbed = Boolean(this.onDragStart?.(wp[0], wp[1]));
        }
      });

      target.addEventListener("pointermove", (e) => {
        if (!dragging) return;
        const rect = target.getBoundingClientRect();
        const px = e.clientX - rect.left;
        const py = e.clientY - rect.top;
        if (this.tool === "cut" && this.cutLine) {
          this.cutLine.x1 = px; this.cutLine.y1 = py; moved = true; return;
        }
        if (bodyGrabbed) {
          const wp = this.screenToWorldPlane(px, py);
          this.onDragMove?.(wp[0], wp[1]); moved = true; return;
        }
        const dx = e.clientX - lastX;
        const dy = e.clientY - lastY;
        if (Math.abs(dx) + Math.abs(dy) > 2) moved = true;
        lastX = e.clientX;
        lastY = e.clientY;
        if (this.mode === "2d") {
          this.ortho.cx -= dx / this.ortho.zoom;
          this.ortho.cy += dy / this.ortho.zoom;
        } else if (panMode) {
          const cam = this.basis();
          const scale = this.camera.distance * 0.0014;
          for (let k = 0; k < 3; k++) {
            this.camera.target[k] -= cam.right[k] * dx * scale - cam.up[k] * dy * scale;
          }
        } else {
          this.camera.yaw -= dx * 0.007;
          this.camera.pitch = Math.max(-1.42, Math.min(1.42, this.camera.pitch + dy * 0.007));
        }
      });

      const finish = (e) => {
        if (!dragging) return;
        dragging = false;
        if (bodyGrabbed) { bodyGrabbed = false; this.onDragEnd?.(); return; }
        if (this.tool === "cut" && this.cutLine) {
          const line = this.cutLine;
          this.cutLine = null;
          if (Math.hypot(line.x1 - line.x0, line.y1 - line.y0) > 12) {
            const p0 = this.screenToWorldPlane(line.x0, line.y0);
            const p1 = this.screenToWorldPlane(line.x1, line.y1);
            const dir = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            const normal = normalize(cross(dir, this.basis().forward));
            this.onCut?.([(p0[0] + p1[0]) * 0.5, (p0[1] + p1[1]) * 0.5, (p0[2] + p1[2]) * 0.5], normal);
          }
          return;
        }
        if (!moved && this.tool !== "path") {
          const rect = target.getBoundingClientRect();
          const hit = this.pick(e.clientX - rect.left, e.clientY - rect.top);
          if (hit !== null) this.onSelect?.(hit);
        }
      };
      target.addEventListener("pointerup", finish);
      target.addEventListener("pointercancel", () => {
        dragging = false;
        if (bodyGrabbed) { bodyGrabbed = false; this.onDragEnd?.(); }
        this.cutLine = null;
      });
      target.addEventListener("contextmenu", (e) => e.preventDefault());
      target.addEventListener("wheel", (e) => {
        e.preventDefault();
        if (this.mode === "2d") {
          this.ortho.zoom = Math.max(24, Math.min(260, this.ortho.zoom * Math.exp(-e.deltaY * 0.0014)));
        } else {
          this.camera.distance = Math.max(1.8, Math.min(26, this.camera.distance * Math.exp(e.deltaY * 0.0012)));
        }
      }, { passive: false });
    };

    attach(this.canvas);
    attach(this.webgpuCanvas);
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
    const dark = document.documentElement.getAttribute("data-theme") === "dark";
    const bgHex = dark ? "#11162a" : (renderCfg.background || "#eaf0f9");
    const bg = hexToRgb(bgHex, dark ? [0.07, 0.09, 0.16] : [0.92, 0.94, 0.98]);

    if (this.mode === "2d") {
      this.syncCanvasVisibility(false);
      this.lastVp = null;
      this.lastPicked = renderScene2d({
        ctx: this.octx,
        width: this.width,
        height: this.height,
        ortho: this.ortho,
        projectPoint: (p, vp) => this.projectPoint(p, vp),
        getMesh: (id) => this.getMesh(editor, id),
        cutLine: this.cutLine,
        bodyState,
        renderCfg,
        selectedId,
        extra,
        bgHex,
        clearGl: this.glBackend ? () => this.glBackend.clear(bg) : null,
        dark,
      });
      return;
    }

    const useGpu = Boolean(this.gpu && !this.gpu.failed && this.backendPreference !== "webgl2");
    this.syncCanvasVisibility(useGpu);

    const cam = this.basis();
    const aspect = this.width / Math.max(1, this.height);
    const view = makeLookAt(cam.eye, this.camera.target, [0, 1, 0]);
    const proj = useGpu
      ? makePerspectiveWebGpu(Math.PI / 4, aspect, 0.15, 140.0)
      : makePerspectiveGl(Math.PI / 4, aspect, 0.15, 140.0);
    const vp = mulMat4(proj, view);
    this.lastVp = vp;

    const az = ((renderCfg.light_azimuth_deg ?? 42) * Math.PI) / 180;
    const el = ((renderCfg.light_elevation_deg ?? 56) * Math.PI) / 180;
    const lightDir = [Math.cos(el) * Math.sin(az), Math.sin(el), Math.cos(el) * Math.cos(az)];
    const ambient = renderCfg.ambient ?? 0.36;
    const algo = renderCfg.algorithm || "shaded";
    const modeInt = algo === "normals" ? 3 : algo === "flat" ? 1 : 0;
    const bumpStrength = renderCfg.bump_strength ?? 0.45;
    const pointLights = extractPointLights(extra);

    const geom = buildSceneGeometry({
      getMesh: (id) => this.getMesh(editor, id),
      projectPoint: (p, m) => this.projectPoint(p, m),
      width: this.width,
      height: this.height,
      bodyState,
      renderCfg,
      selectedId,
      extra,
      vp,
      dark,
    });
    this.lastPicked = geom.pickItems;

    let rendered = false;
    if (useGpu) {
      this.backendName = "WebGPU";
      rendered = this.gpu.renderFrame({
        pw: this.pw, ph: this.ph, bg, vp, lightDir, eye: cam.eye, ambient,
        algo, modeInt, bumpStrength, pointLights, geom,
      });
    }
    if (!rendered && this.glBackend) {
      this.syncCanvasVisibility(false);
      this.backendName = "WebGL2";
      const glVp = useGpu ? mulMat4(makePerspectiveGl(Math.PI / 4, aspect, 0.15, 140.0), view) : vp;
      this.glBackend.renderFrame({
        bg, vp: glVp, lightDir, eye: cam.eye, ambient,
        algo, modeInt, bumpStrength, pointLights, geom,
      });
      rendered = true;
    }
    if (!rendered) {
      this.backendName = "Canvas 2D";
      this.lastPicked = renderScene2d({
        ctx: this.octx,
        width: this.width,
        height: this.height,
        ortho: this.ortho,
        projectPoint: (p, m) => this.projectPoint(p, m),
        getMesh: (id) => this.getMesh(editor, id),
        cutLine: this.cutLine,
        bodyState,
        renderCfg,
        selectedId,
        extra,
        bgHex,
        clearGl: null,
        dark,
      });
      return;
    }

    drawOverlay3d({
      ctx: this.octx,
      width: this.width,
      height: this.height,
      projectPoint: (p, m) => this.projectPoint(p, m),
      lastPicked: this.lastPicked,
      cutLine: this.cutLine,
      bodyState,
      renderCfg,
      selectedId,
      extra,
      vp,
      dark,
    });
  }
}
