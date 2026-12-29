// Real-time switchable WebGPU / WebGL2 renderer with 24-bit hardware depth buffer,
// procedural bump/albedo textures generated in Rust, polygon offset to prevent z-fighting,
// plus a crisp 2D overlay canvas for axes, lights, cameras, contact clusters, simulation
// islands, spring coils, velocity arrows, URDF robot paths, 2D drag tethers, and the Cut laser.

import { WebGpuBackend } from "./webgpu_backend.js";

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

function makePerspective(fovY, aspect, near, far) {
  const f = 1 / Math.tan(fovY * 0.5);
  const nf = 1 / (near - far);
  return new Float32Array([
    f / aspect, 0, 0, 0,
    0, f, 0, 0,
    0, 0, (far + near) * nf, -1,
    0, 0, 2 * far * near * nf, 0,
  ]);
}

function makeLookAt(eye, target, up) {
  const z = normalize([eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]]);
  const x = normalize(cross(up, z));
  const y = cross(z, x);
  return new Float32Array([
    x[0], y[0], z[0], 0,
    x[1], y[1], z[1], 0,
    x[2], y[2], z[2], 0,
    -dot(x, eye), -dot(y, eye), -dot(z, eye), 1,
  ]);
}

function mulMat4(a, b) {
  const out = new Float32Array(16);
  for (let col = 0; col < 4; col++) {
    for (let row = 0; row < 4; row++) {
      out[col * 4 + row] =
        a[row] * b[col * 4] +
        a[4 + row] * b[col * 4 + 1] +
        a[8 + row] * b[col * 4 + 2] +
        a[12 + row] * b[col * 4 + 3];
    }
  }
  return out;
}

function hexToRgb(hex, fallback = [0.93, 0.95, 0.98]) {
  if (typeof hex !== "string" || !hex.startsWith("#") || hex.length !== 7) return fallback;
  return [
    parseInt(hex.slice(1, 3), 16) / 255,
    parseInt(hex.slice(3, 5), 16) / 255,
    parseInt(hex.slice(5, 7), 16) / 255,
  ];
}

function makeSphereMesh(latBands = 10, lonBands = 16) {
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
      if (lat > 0) faces.push([a, b, a + 1]);
      if (lat < latBands - 1) faces.push([a + 1, b, b + 1]);
    }
  }
  return { verts, faces };
}

function makeCylinderMesh(segs = 18) {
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
    faces.push([b0, t1, t0], [b0, b1, t1]);
    faces.push([botCenter, b1, b0]);
    faces.push([topCenter, t0, t1]);
  }
  return { verts, faces };
}

const SPHERE_MESH = makeSphereMesh(10, 16);
const LOW_SPHERE_MESH = makeSphereMesh(6, 10);
const CYL_MESH = makeCylinderMesh(18);

const TRI_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec3 a_col;
uniform mat4 u_vp;
out vec3 v_pos;
out vec3 v_norm;
out vec3 v_col;
void main() {
  v_pos = a_pos;
  v_norm = a_norm;
  v_col = a_col;
  gl_Position = u_vp * vec4(a_pos, 1.0);
}`;

const TRI_FS = `#version 300 es
precision highp float;
in vec3 v_pos;
in vec3 v_norm;
in vec3 v_col;
uniform vec3 u_light;
uniform vec3 u_eye;
uniform float u_ambient;
uniform int u_mode;
uniform float u_alpha;
uniform float u_bump_strength;
uniform sampler2D u_albedo_tex;
uniform sampler2D u_bump_tex;
uniform int u_extra_light_count;
uniform vec4 u_extra_light_pos[4];
uniform vec3 u_extra_light_col[4];
out vec4 o_color;
void main() {
  vec3 n = normalize(v_norm);
  if (!gl_FrontFacing) n = -n;

  vec3 an = abs(n);
  vec2 uv = (an.y >= an.x && an.y >= an.z) ? v_pos.xz * 0.45
          : (an.x >= an.z) ? v_pos.zy * 0.45 : v_pos.xy * 0.45;
  vec3 texA = texture(u_albedo_tex, uv).rgb;
  vec3 bumpN = texture(u_bump_tex, uv).xyz * 2.0 - 1.0;
  vec3 refUp = abs(n.y) > 0.9 ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0);
  vec3 t = normalize(cross(refUp, n));
  vec3 b = cross(n, t);
  float bs = u_bump_strength * 0.34;
  n = normalize(n + t * (bumpN.x * bs) + b * (bumpN.y * bs));

  if (u_mode == 3) {
    o_color = vec4(n * 0.5 + 0.5, u_alpha);
    return;
  }
  vec3 base = v_col * mix(vec3(1.0), texA, clamp(u_bump_strength * 0.72, 0.0, 0.85));
  vec3 ldir = normalize(u_light);
  float ndl = max(dot(n, ldir), 0.0);
  vec3 viewDir = normalize(u_eye - v_pos);
  vec3 halfVec = normalize(ldir + viewDir);
  float spec = pow(max(dot(n, halfVec), 0.0), 38.0) * 0.24;
  float hemi = 0.72 + 0.28 * (0.5 + 0.5 * n.y);
  float rim = pow(1.0 - max(dot(n, viewDir), 0.0), 3.0) * 0.14;
  vec3 col;
  if (u_mode == 1) {
    col = base * (0.42 + 0.62 * ndl);
  } else {
    col = base * (u_ambient * hemi + (1.0 - u_ambient) * ndl * 0.92) + vec3(spec + rim);
    for (int i = 0; i < 4; i++) {
      if (i >= u_extra_light_count) break;
      vec3 toL = u_extra_light_pos[i].xyz - v_pos;
      float d = max(length(toL), 0.1);
      float range = max(u_extra_light_pos[i].w, 1.0);
      float att = clamp(1.0 - d / range, 0.0, 1.0);
      float pDiff = max(dot(n, toL / d), 0.0) * att * att * 0.65;
      col += base * u_extra_light_col[i] * pDiff;
    }
  }
  o_color = vec4(clamp(col, 0.0, 1.0), u_alpha);
}`;

const LINE_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_col;
uniform mat4 u_vp;
out vec3 v_col;
void main() {
  v_col = a_col;
  gl_Position = u_vp * vec4(a_pos, 1.0);
}`;

const LINE_FS = `#version 300 es
precision highp float;
in vec3 v_col;
uniform float u_alpha;
out vec4 o_color;
void main() {
  o_color = vec4(v_col, u_alpha);
}`;

function compileProgram(gl, vsSrc, fsSrc) {
  const mk = (type, src) => {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      throw new Error(gl.getShaderInfoLog(sh) || "shader compile error");
    }
    return sh;
  };
  const prog = gl.createProgram();
  const vs = mk(gl.VERTEX_SHADER, vsSrc);
  const fs = mk(gl.FRAGMENT_SHADER, fsSrc);
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    throw new Error(gl.getProgramInfoLog(prog) || "shader link error");
  }
  return prog;
}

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
    this.activeTextureKind = "";
    this.camera = { yaw: 0.54, pitch: 0.36, distance: 8.6, target: [0.0, 1.1, 0.0] };
    this.ortho = { cx: 0.0, cy: 1.6, zoom: 82 };
    this.meshCache = new Map();
    this.lastPicked = [];
    this.cutLine = null;
    this.lastVp = null;
    this.width = 800;
    this.height = 560;
    this.gl = null;

    try {
      const gl = canvas.getContext("webgl2", { antialias: true, depth: true, preserveDrawingBuffer: true });
      if (gl) {
        this.gl = gl;
        this.backendName = "WebGL2";
        this.initGl(gl);
      }
    } catch {
      this.gl = null;
    }
    if (!this.gl) {
      this.backendName = "Canvas 2D";
      this.ctx2d = canvas.getContext("2d");
    }

    this.bindInput();
    this.resize();
  }

  async setBackendPreference(pref) {
    this.backendPreference = pref || "auto";
    if ((this.backendPreference === "auto" || this.backendPreference === "webgpu") && !this.gpuTried && this.webgpuCanvas) {
      this.gpuTried = true;
      const backend = await WebGpuBackend.tryCreate(this.webgpuCanvas);
      if (backend) {
        this.gpu = backend;
        this.activeTextureKind = "";
      }
    }
    const useGpu = this.gpu && this.backendPreference !== "webgl2" && this.mode === "3d";
    if (this.webgpuCanvas) this.webgpuCanvas.hidden = !useGpu;
    this.backendName = useGpu ? "WebGPU" : (this.gl ? "WebGL2" : "Canvas 2D");
    this.onBackendChange?.(this.backendName, Boolean(this.gpu));
  }

  initGl(gl) {
    this.triProg = compileProgram(gl, TRI_VS, TRI_FS);
    this.triLoc = {
      vp: gl.getUniformLocation(this.triProg, "u_vp"),
      light: gl.getUniformLocation(this.triProg, "u_light"),
      eye: gl.getUniformLocation(this.triProg, "u_eye"),
      ambient: gl.getUniformLocation(this.triProg, "u_ambient"),
      mode: gl.getUniformLocation(this.triProg, "u_mode"),
      alpha: gl.getUniformLocation(this.triProg, "u_alpha"),
      bumpStrength: gl.getUniformLocation(this.triProg, "u_bump_strength"),
      albedoTex: gl.getUniformLocation(this.triProg, "u_albedo_tex"),
      bumpTex: gl.getUniformLocation(this.triProg, "u_bump_tex"),
      extraCount: gl.getUniformLocation(this.triProg, "u_extra_light_count"),
      extraPos: gl.getUniformLocation(this.triProg, "u_extra_light_pos"),
      extraCol: gl.getUniformLocation(this.triProg, "u_extra_light_col"),
    };
    this.triVao = gl.createVertexArray();
    this.triBuf = gl.createBuffer();
    gl.bindVertexArray(this.triVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.triBuf);
    const triStride = 9 * 4;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, triStride, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, triStride, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 3, gl.FLOAT, false, triStride, 24);

    // Default 2x2 procedural texture handles.
    this.glAlbedoTex = this.createGlTex(gl, 2, new Uint8Array(16).fill(255));
    this.glBumpTex = this.createGlTex(gl, 2, new Uint8Array([128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255, 128]));

    this.lineProg = compileProgram(gl, LINE_VS, LINE_FS);
    this.lineLoc = {
      vp: gl.getUniformLocation(this.lineProg, "u_vp"),
      alpha: gl.getUniformLocation(this.lineProg, "u_alpha"),
    };
    this.lineVao = gl.createVertexArray();
    this.lineBuf = gl.createBuffer();
    gl.bindVertexArray(this.lineVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.lineBuf);
    const lineStride = 6 * 4;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, lineStride, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, lineStride, 12);
    gl.bindVertexArray(null);
  }

  createGlTex(gl, size, bytes) {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    return tex;
  }

  syncProceduralTexture(kind, albedoBytes, bumpBytes, size) {
    if (!kind || kind === this.activeTextureKind) return;
    this.activeTextureKind = kind;
    if (this.gl) {
      const gl = this.gl;
      gl.bindTexture(gl.TEXTURE_2D, this.glAlbedoTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, albedoBytes);
      gl.bindTexture(gl.TEXTURE_2D, this.glBumpTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, bumpBytes);
    }
    if (this.gpu) {
      this.gpu.uploadProceduralMaps(albedoBytes, bumpBytes, size);
    }
  }

  resize() {
    const rect = this.canvas.getBoundingClientRect();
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
    this.octx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (this.gl) this.gl.viewport(0, 0, pw, ph);
    if (this.ctx2d) this.ctx2d.setTransform(dpr, 0, 0, dpr, 0, 0);
    this.pw = pw;
    this.ph = ph;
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
    const ndcX = clipX / clipW;
    const ndcY = clipY / clipW;
    return {
      x: (ndcX * 0.5 + 0.5) * this.width,
      y: (-ndcY * 0.5 + 0.5) * this.height,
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

        if (this.tool === "cut") {
          this.cutLine = { x0: px, y0: py, x1: px, y1: py };
        } else if (this.tool === "path") {
          const wp = this.screenToWorldPlane(px, py);
          this.onAddWaypoint?.(wp);
        } else if (this.tool === "drag") {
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
          this.cutLine.x1 = px;
          this.cutLine.y1 = py;
          moved = true;
          return;
        }
        if (bodyGrabbed) {
          const wp = this.screenToWorldPlane(px, py);
          this.onDragMove?.(wp[0], wp[1]);
          moved = true;
          return;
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
        if (bodyGrabbed) {
          bodyGrabbed = false;
          this.onDragEnd?.();
          return;
        }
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

  pushMesh(triVerts, edgeVerts, mesh, pos, q, scale, rgb, addEdges) {
    const world = mesh.verts.map((v) => {
      const r = rotateQuat(q, [v[0] * scale[0], v[1] * scale[1], v[2] * scale[2]]);
      return [pos[0] + r[0], pos[1] + r[1], pos[2] + r[2]];
    });
    for (const face of mesh.faces) {
      if (face.length < 3) continue;
      const p0 = world[face[0]];
      const p1 = world[face[1]];
      const p2 = world[face[2]];
      if (!p0 || !p1 || !p2) continue;
      const n = normalize(cross(
        [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
        [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
      ));
      for (let t = 1; t < face.length - 1; t++) {
        const a = world[face[0]];
        const b = world[face[t]];
        const c = world[face[t + 1]];
        triVerts.push(
          a[0], a[1], a[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
          b[0], b[1], b[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
          c[0], c[1], c[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
        );
      }
      if (addEdges) {
        const edgeCol = addEdges;
        for (let k = 0; k < face.length; k++) {
          const va = world[face[k]];
          const vb = world[face[(k + 1) % face.length]];
          edgeVerts.push(va[0], va[1], va[2], edgeCol[0], edgeCol[1], edgeCol[2], vb[0], vb[1], vb[2], edgeCol[0], edgeCol[1], edgeCol[2]);
        }
      }
    }
  }

  buildGeometry(editor, bodyState, renderCfg, selectedId, extra, vp, dark) {
    const algo = renderCfg.algorithm || "shaded";
    const showTets = Boolean(renderCfg.show_tets || algo === "tet-wireframe");
    const floorVerts = [];
    const gridLines = [];
    const solidVerts = [];
    const softVerts = [];
    const wireVerts = [];
    const tetVerts = [];
    const pickItems = [];
    const stride = 19;

    const floorSize = 22;
    const fc = dark ? [0.13, 0.17, 0.25] : [0.87, 0.91, 0.96];
    floorVerts.push(
      -floorSize, -0.004, -floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
      -floorSize, -0.004, floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
      floorSize, -0.004, floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
      -floorSize, -0.004, -floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
      floorSize, -0.004, floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
      floorSize, -0.004, -floorSize, 0, 1, 0, fc[0], fc[1], fc[2],
    );

    if (renderCfg.show_grid !== false) {
      const gc = dark ? [0.24, 0.31, 0.44] : [0.7, 0.77, 0.86];
      const major = dark ? [0.39, 0.47, 0.65] : [0.54, 0.62, 0.75];
      for (let g = -10; g <= 10; g++) {
        const col = g === 0 ? major : gc;
        gridLines.push(g, 0.003, -10, col[0], col[1], col[2], g, 0.003, 10, col[0], col[1], col[2]);
        gridLines.push(-10, 0.003, g, col[0], col[1], col[2], 10, 0.003, g, col[0], col[1], col[2]);
      }
    }

    for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
      const id = bodyState[i];
      const kind = bodyState[i + 1];
      const pos = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
      const q = [bodyState[i + 5], bodyState[i + 6], bodyState[i + 7], bodyState[i + 8]];
      const a = bodyState[i + 9];
      const b = bodyState[i + 10];
      const c = bodyState[i + 11];
      const baseRgb = [bodyState[i + 12], bodyState[i + 13], bodyState[i + 14]];
      const sleeping = bodyState[i + 15] > 0.5;
      if (kind === 0) continue;

      const sp = this.projectPoint(pos, vp);
      if (sp) {
        const boundR = kind === 1 ? Math.hypot(a, b, c) : kind === 2 ? a : Math.max(a + b, 0.55);
        const radPx = (boundR * Math.min(this.width, this.height) * 0.9) / Math.max(0.5, sp.w);
        pickItems.push({ id, x: sp.x, y: sp.y, z: sp.w, r: Math.max(14, radPx) });
      }

      const isSel = id === selectedId;
      const rgb = algo === "contacts" ? (sleeping ? [0.46, 0.56, 0.72] : [0.96, 0.45, 0.36]) : baseRgb;
      // Only outline crisp box edges when selected so curved/voxel meshes stay clean.
      const edgeCol = algo === "wireframe" ? rgb : (isSel && kind === 1 ? [0.98, 0.62, 0.14] : null);

      let mesh;
      let scale = [1, 1, 1];
      if (kind === 1) { mesh = { verts: UNIT_CUBE_VERTS, faces: UNIT_CUBE_FACES }; scale = [a, b, c]; }
      else if (kind === 2) { mesh = SPHERE_MESH; scale = [a, a, a]; }
      else if (kind === 3) { mesh = CYL_MESH; scale = [a, 2 * (a + b), a]; }
      else if (kind === 4) { mesh = CYL_MESH; scale = [a, b, a]; }
      else { mesh = this.getMesh(editor, id); }
      this.pushMesh(solidVerts, wireVerts, mesh, pos, q, scale, rgb, edgeCol);
    }

    const water = extra.waterParticles || [];
    for (let i = 0; i + 3 < water.length; i += 4) {
      const p = [water[i], water[i + 1], water[i + 2]];
      const r = water[i + 3];
      this.pushMesh(solidVerts, wireVerts, LOW_SPHERE_MESH, p, [1, 0, 0, 0], [r, r, r], [0.16, 0.68, 0.97], null);
    }

    const soft = extra.softSurfaces || [];
    for (let i = 0; i + 11 < soft.length; i += 12) {
      const p0 = [soft[i], soft[i + 1], soft[i + 2]];
      const p1 = [soft[i + 3], soft[i + 4], soft[i + 5]];
      const p2 = [soft[i + 6], soft[i + 7], soft[i + 8]];
      const rgb = [soft[i + 9], soft[i + 10], soft[i + 11]];
      const n = normalize(cross([p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]], [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]]));
      softVerts.push(
        p0[0], p0[1], p0[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
        p1[0], p1[1], p1[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
        p2[0], p2[1], p2[2], n[0], n[1], n[2], rgb[0], rgb[1], rgb[2],
      );
      if (algo === "wireframe") {
        wireVerts.push(
          p0[0], p0[1], p0[2], rgb[0], rgb[1], rgb[2], p1[0], p1[1], p1[2], rgb[0], rgb[1], rgb[2],
          p1[0], p1[1], p1[2], rgb[0], rgb[1], rgb[2], p2[0], p2[1], p2[2], rgb[0], rgb[1], rgb[2],
          p2[0], p2[1], p2[2], rgb[0], rgb[1], rgb[2], p0[0], p0[1], p0[2], rgb[0], rgb[1], rgb[2],
        );
      }
    }

    if (showTets && extra.tetEdges?.length) {
      const te = extra.tetEdges;
      const tc = dark ? [0.99, 0.85, 0.36] : [0.08, 0.2, 0.42];
      for (let i = 0; i + 5 < te.length; i += 6) {
        tetVerts.push(te[i], te[i + 1], te[i + 2], tc[0], tc[1], tc[2], te[i + 3], te[i + 4], te[i + 5], tc[0], tc[1], tc[2]);
      }
    }

    return { floorVerts, gridLines, solidVerts, softVerts, wireVerts, tetVerts, pickItems };
  }

  render(editor, bodyState, renderCfg, selectedId, extra = {}) {
    this.resize();
    const dark = document.documentElement.getAttribute("data-theme") === "dark";
    const bgHex = dark ? "#11162a" : (renderCfg.background || "#eaf0f9");
    const bg = hexToRgb(bgHex, dark ? [0.07, 0.09, 0.16] : [0.92, 0.94, 0.98]);
    const cam = this.basis();
    const aspect = this.width / Math.max(1, this.height);
    const vp = this.mode === "2d"
      ? null
      : mulMat4(makePerspective(Math.PI / 4, aspect, 0.15, 140.0), makeLookAt(cam.eye, this.camera.target, [0, 1, 0]));
    this.lastVp = vp;

    if (this.mode === "2d") {
      if (this.webgpuCanvas) this.webgpuCanvas.hidden = true;
      this.renderOverlayOnly2d(editor, bodyState, renderCfg, selectedId, extra, bgHex, dark);
      return;
    }

    const az = ((renderCfg.light_azimuth_deg ?? 42) * Math.PI) / 180;
    const el = ((renderCfg.light_elevation_deg ?? 56) * Math.PI) / 180;
    const lightDir = [Math.cos(el) * Math.sin(az), Math.sin(el), Math.cos(el) * Math.cos(az)];
    const ambient = renderCfg.ambient ?? 0.36;
    const algo = renderCfg.algorithm || "shaded";
    const modeInt = algo === "normals" ? 3 : algo === "flat" ? 1 : 0;
    const bumpStrength = renderCfg.bump_strength ?? 0.45;
    const geom = this.buildGeometry(editor, bodyState, renderCfg, selectedId, extra, vp, dark);
    this.lastPicked = geom.pickItems;

    const useGpu = Boolean(this.gpu && this.backendPreference !== "webgl2");
    if (this.webgpuCanvas) this.webgpuCanvas.hidden = !useGpu;
    if (useGpu) {
      this.backendName = "WebGPU";
      this.gpu.renderFrame({
        pw: this.pw,
        ph: this.ph,
        bg,
        vp,
        lightDir,
        eye: cam.eye,
        ambient,
        modeInt,
        bumpStrength,
        floorVerts: geom.floorVerts,
        solidVerts: algo === "wireframe" ? [] : geom.solidVerts,
        softVerts: algo === "wireframe" ? [] : geom.softVerts,
        lineVerts: [...geom.gridLines, ...geom.wireVerts],
        tetVerts: geom.tetVerts,
      });
    } else if (this.gl) {
      this.backendName = "WebGL2";
      this.renderGl(this.gl, geom, renderCfg, extra, cam, vp, bg, lightDir, ambient, algo, modeInt, bumpStrength);
    } else {
      this.backendName = "Canvas 2D";
      this.renderOverlayOnly2d(editor, bodyState, renderCfg, selectedId, extra, bgHex, dark);
      return;
    }

    this.drawOverlay(bodyState, renderCfg, selectedId, extra, vp, dark);
  }

  renderGl(gl, geom, _renderCfg, extra, cam, vp, bg, lightDir, ambient, algo, modeInt, bumpStrength) {
    gl.clearColor(bg[0], bg[1], bg[2], 1.0);
    gl.clearDepth(1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

    const lights = (extra.nodes || []).filter((n) => n.visible && n.kind?.type === "light").slice(0, 4);
    const lPos = new Float32Array(16);
    const lCol = new Float32Array(12);
    lights.forEach((l, i) => {
      lPos[i * 4] = l.position[0];
      lPos[i * 4 + 1] = l.position[1];
      lPos[i * 4 + 2] = l.position[2];
      lPos[i * 4 + 3] = l.kind.range || 16.0;
      const rgb = hexToRgb(l.color, [1, 0.96, 0.88]);
      const inten = l.kind.intensity || 1.2;
      lCol[i * 3] = rgb[0] * inten;
      lCol[i * 3 + 1] = rgb[1] * inten;
      lCol[i * 3 + 2] = rgb[2] * inten;
    });

    const drawTris = (arr, alpha, offsetFill, modeOverride, useBump) => {
      if (!arr.length) return;
      gl.useProgram(this.triProg);
      gl.uniformMatrix4fv(this.triLoc.vp, false, vp);
      gl.uniform3fv(this.triLoc.light, lightDir);
      gl.uniform3fv(this.triLoc.eye, cam.eye);
      gl.uniform1f(this.triLoc.ambient, ambient);
      gl.uniform1i(this.triLoc.mode, modeOverride ?? modeInt);
      gl.uniform1f(this.triLoc.alpha, alpha);
      gl.uniform1f(this.triLoc.bumpStrength, useBump ? bumpStrength : 0.0);
      gl.uniform1i(this.triLoc.extraCount, lights.length);
      gl.uniform4fv(this.triLoc.extraPos, lPos);
      gl.uniform3fv(this.triLoc.extraCol, lCol);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.glAlbedoTex);
      gl.uniform1i(this.triLoc.albedoTex, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.glBumpTex);
      gl.uniform1i(this.triLoc.bumpTex, 1);

      if (offsetFill) {
        gl.enable(gl.POLYGON_OFFSET_FILL);
        gl.polygonOffset(1.6, 1.6);
      }
      gl.bindVertexArray(this.triVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.triBuf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.TRIANGLES, 0, arr.length / 9);
      if (offsetFill) gl.disable(gl.POLYGON_OFFSET_FILL);
    };

    const drawLines = (arr, alpha, depthWrite = false) => {
      if (!arr.length) return;
      gl.useProgram(this.lineProg);
      gl.uniformMatrix4fv(this.lineLoc.vp, false, vp);
      gl.uniform1f(this.lineLoc.alpha, alpha);
      gl.depthMask(depthWrite);
      gl.bindVertexArray(this.lineVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.lineBuf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.LINES, 0, arr.length / 6);
      gl.depthMask(true);
    };

    drawTris(geom.floorVerts, 1.0, true, 0, false);
    drawLines(geom.gridLines, 0.85, false);
    if (algo !== "wireframe") {
      drawTris(geom.solidVerts, algo === "tet-wireframe" ? 0.52 : 1.0, true, undefined, true);
      drawTris(geom.softVerts, algo === "tet-wireframe" ? 0.42 : 0.94, true, undefined, true);
    }
    drawLines(geom.wireVerts, 0.95, false);
    drawLines(geom.tetVerts, algo === "tet-wireframe" ? 0.92 : 0.65, false);
  }

  drawGizmosAndOverlays(ctx, renderCfg, selectedId, extra, vp, dark) {
    // 1. Placeable Light & Camera gizmos
    const nodes = extra.nodes || [];
    for (const node of nodes) {
      if (!node.visible) continue;
      if (node.kind?.type === "light" && renderCfg.show_lights !== false) {
        const sp = this.projectPoint(node.position, vp);
        if (!sp) continue;
        const isSel = node.id === selectedId;
        ctx.save();
        ctx.strokeStyle = isSel ? "#f59e0b" : "#facc15";
        ctx.fillStyle = node.color || "#fde047";
        ctx.lineWidth = isSel ? 2.4 : 1.6;
        ctx.beginPath();
        ctx.arc(sp.x, sp.y, 7, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        for (let k = 0; k < 8; k++) {
          const a = (k * Math.PI) / 4;
          ctx.beginPath();
          ctx.moveTo(sp.x + Math.cos(a) * 10, sp.y + Math.sin(a) * 10);
          ctx.lineTo(sp.x + Math.cos(a) * 15, sp.y + Math.sin(a) * 15);
          ctx.stroke();
        }
        ctx.font = "700 10px ui-sans-serif, system-ui, sans-serif";
        ctx.fillStyle = dark ? "#fef08a" : "#854d0e";
        ctx.fillText(node.name, sp.x + 12, sp.y - 8);
        ctx.restore();
      } else if (node.kind?.type === "camera" && renderCfg.show_cameras !== false) {
        const sp = this.projectPoint(node.position, vp);
        const tp = this.projectPoint(node.kind.target || [0, 1, 0], vp);
        if (!sp) continue;
        ctx.save();
        if (tp) {
          ctx.strokeStyle = "rgba(34, 211, 238, 0.45)";
          ctx.setLineDash([4, 4]);
          ctx.beginPath();
          ctx.moveTo(sp.x, sp.y);
          ctx.lineTo(tp.x, tp.y);
          ctx.stroke();
          ctx.setLineDash([]);
        }
        ctx.fillStyle = node.id === selectedId ? "#f59e0b" : "#06b6d4";
        ctx.strokeStyle = "#fff";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.roundRect(sp.x - 8, sp.y - 6, 16, 12, 3);
        ctx.fill();
        ctx.stroke();
        ctx.font = "700 10px ui-sans-serif, system-ui, sans-serif";
        ctx.fillStyle = dark ? "#67e8f9" : "#0e7490";
        ctx.fillText("CAM", sp.x + 11, sp.y + 3);
        ctx.restore();
      }
    }

    // 2. URDF Robot Waypoint Path
    const rpath = extra.robotPath || [];
    if (rpath.length >= 3) {
      ctx.save();
      ctx.strokeStyle = "#10b981";
      ctx.lineWidth = 2.2;
      ctx.setLineDash([6, 4]);
      ctx.beginPath();
      let started = false;
      for (let i = 0; i + 2 < rpath.length; i += 3) {
        const sp = this.projectPoint([rpath[i], rpath[i + 1], rpath[i + 2]], vp);
        if (!sp) continue;
        if (!started) { ctx.moveTo(sp.x, sp.y); started = true; }
        else ctx.lineTo(sp.x, sp.y);
      }
      if (rpath.length >= 6) {
        const first = this.projectPoint([rpath[0], rpath[1], rpath[2]], vp);
        if (first) ctx.lineTo(first.x, first.y);
      }
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.font = "700 10px ui-monospace, monospace";
      for (let i = 0; i + 2 < rpath.length; i += 3) {
        const sp = this.projectPoint([rpath[i], rpath[i + 1], rpath[i + 2]], vp);
        if (!sp) continue;
        ctx.fillStyle = "#10b981";
        ctx.beginPath();
        ctx.arc(sp.x, sp.y, 4.5, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = dark ? "#a7f3d0" : "#065f46";
        ctx.fillText(String(i / 3 + 1), sp.x + 6, sp.y - 5);
      }
      ctx.restore();
    }

    // 3. Built-in Contact Clusters & Simulation Islands
    const dbg = extra.debugOverlays;
    if (dbg && renderCfg.show_contact_clusters && dbg.clusters?.length) {
      for (const patch of dbg.clusters) {
        const c = patch.centroid;
        const n = patch.normal;
        const u = patch.tangent_u;
        const v = patch.tangent_v;
        const hu = Math.max(0.08, patch.extents[0]);
        const hv = Math.max(0.08, patch.extents[1]);
        const corners = [
          [c[0] + u[0] * hu + v[0] * hv, c[1] + u[1] * hu + v[1] * hv, c[2] + u[2] * hu + v[2] * hv],
          [c[0] - u[0] * hu + v[0] * hv, c[1] - u[1] * hu + v[1] * hv, c[2] - u[2] * hu + v[2] * hv],
          [c[0] - u[0] * hu - v[0] * hv, c[1] - u[1] * hu - v[1] * hv, c[2] - u[2] * hu - v[2] * hv],
          [c[0] + u[0] * hu - v[0] * hv, c[1] + u[1] * hu - v[1] * hv, c[2] + u[2] * hu - v[2] * hv],
        ].map((p) => this.projectPoint(p, vp));
        if (corners.every(Boolean)) {
          ctx.fillStyle = "rgba(249, 115, 22, 0.25)";
          ctx.strokeStyle = "#f97316";
          ctx.lineWidth = 1.6;
          ctx.beginPath();
          ctx.moveTo(corners[0].x, corners[0].y);
          for (let k = 1; k < 4; k++) ctx.lineTo(corners[k].x, corners[k].y);
          ctx.closePath();
          ctx.fill();
          ctx.stroke();
        }
        const cp = this.projectPoint(c, vp);
        const np = this.projectPoint([c[0] + n[0] * 0.4, c[1] + n[1] * 0.4, c[2] + n[2] * 0.4], vp);
        if (cp && np) {
          ctx.strokeStyle = "#ea580c";
          ctx.lineWidth = 2;
          ctx.beginPath();
          ctx.moveTo(cp.x, cp.y);
          ctx.lineTo(np.x, np.y);
          ctx.stroke();
        }
      }
    }

    if (dbg && renderCfg.show_islands && dbg.islands?.length) {
      ctx.font = "700 10px ui-sans-serif, system-ui, sans-serif";
      for (const isl of dbg.islands) {
        const lo = isl.aabb_min;
        const hi = isl.aabb_max;
        const pts = [
          [lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]],
          [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]],
          [lo[0], lo[1], hi[2]], [hi[0], lo[1], hi[2]],
          [hi[0], hi[1], hi[2]], [lo[0], hi[1], hi[2]],
        ].map((p) => this.projectPoint(p, vp)).filter(Boolean);
        if (pts.length < 2) continue;
        let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
        for (const p of pts) {
          x0 = Math.min(x0, p.x); y0 = Math.min(y0, p.y);
          x1 = Math.max(x1, p.x); y1 = Math.max(y1, p.y);
        }
        ctx.save();
        ctx.strokeStyle = isl.color;
        ctx.lineWidth = 1.8;
        ctx.setLineDash([5, 4]);
        ctx.strokeRect(x0 - 4, y0 - 4, x1 - x0 + 8, y1 - y0 + 8);
        ctx.setLineDash([]);
        ctx.fillStyle = isl.color;
        ctx.fillText(`Island ${isl.id} (${isl.count}${isl.sleeping ? " zzz" : ""})`, x0 - 2, y0 - 7);
        ctx.restore();
      }
    }

    // 4. Active 2D Drag Constraint Tether
    const drag = extra.dragSegment || [];
    if (drag.length === 6) {
      const a = this.projectPoint([drag[0], drag[1], drag[2]], vp);
      const b = this.projectPoint([drag[3], drag[4], drag[5]], vp);
      if (a && b) {
        ctx.strokeStyle = "#06b6d4";
        ctx.lineWidth = 2.6;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
        ctx.fillStyle = "#22d3ee";
        ctx.beginPath();
        ctx.arc(a.x, a.y, 4.5, 0, Math.PI * 2);
        ctx.arc(b.x, b.y, 5.5, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  drawOverlay(bodyState, renderCfg, selectedId, extra, vp, dark) {
    const ctx = this.octx;
    ctx.clearRect(0, 0, this.width, this.height);

    if (renderCfg.show_axes !== false) {
      const origin = this.projectPoint([0, 0.015, 0], vp);
      if (origin) {
        const axes = [
          [[1.4, 0.015, 0], "#ef4444", "X"],
          [[0, 1.4, 0], "#22c55e", "Y"],
          [[0, 0.015, 1.4], "#3b82f6", "Z"],
        ];
        ctx.font = "700 10px ui-monospace, monospace";
        for (const [end, color, label] of axes) {
          const ep = this.projectPoint(end, vp);
          if (!ep) continue;
          ctx.strokeStyle = color;
          ctx.lineWidth = 2;
          ctx.beginPath();
          ctx.moveTo(origin.x, origin.y);
          ctx.lineTo(ep.x, ep.y);
          ctx.stroke();
          ctx.fillStyle = color;
          ctx.fillText(label, ep.x + 4, ep.y - 4);
        }
      }
    }

    const springs = extra.springs || [];
    for (let i = 0; i + 6 < springs.length; i += 7) {
      const pa = [springs[i], springs[i + 1], springs[i + 2]];
      const pb = [springs[i + 3], springs[i + 4], springs[i + 5]];
      const coils = 10;
      const dx = pb[0] - pa[0], dy = pb[1] - pa[1], dz = pb[2] - pa[2];
      const side = normalize(cross([dx, dy, dz], [0, 0, 1]));
      ctx.strokeStyle = dark ? "#34d399" : "#0f766e";
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      for (let s = 0; s <= coils; s++) {
        const t = s / coils;
        const off = s === 0 || s === coils ? 0 : (s % 2 === 0 ? 0.14 : -0.14);
        const sp = this.projectPoint([pa[0] + dx * t + side[0] * off, pa[1] + dy * t + side[1] * off, pa[2] + dz * t + side[2] * off], vp);
        if (!sp) continue;
        if (s === 0) ctx.moveTo(sp.x, sp.y);
        else ctx.lineTo(sp.x, sp.y);
      }
      ctx.stroke();
    }

    if (renderCfg.show_velocities || renderCfg.algorithm === "contacts") {
      const stride = 19;
      ctx.strokeStyle = dark ? "#fb923c" : "#ea580c";
      ctx.lineWidth = 2;
      for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
        const vel = [bodyState[i + 16], bodyState[i + 17], bodyState[i + 18]];
        if (Math.hypot(vel[0], vel[1], vel[2]) < 0.15) continue;
        const p0 = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
        const p1 = [p0[0] + vel[0] * 0.25, p0[1] + vel[1] * 0.25, p0[2] + vel[2] * 0.25];
        const s0 = this.projectPoint(p0, vp);
        const s1 = this.projectPoint(p1, vp);
        if (!s0 || !s1) continue;
        ctx.beginPath();
        ctx.moveTo(s0.x, s0.y);
        ctx.lineTo(s1.x, s1.y);
        ctx.stroke();
      }
    }

    this.drawGizmosAndOverlays(ctx, renderCfg, selectedId, extra, vp, dark);

    const sel = this.lastPicked.find((item) => item.id === selectedId);
    if (sel) {
      ctx.strokeStyle = "rgba(245, 158, 11, 0.9)";
      ctx.lineWidth = 1.6;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.arc(sel.x, sel.y, Math.min(80, Math.max(18, sel.r * 0.72)), 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    if (this.cutLine) {
      ctx.strokeStyle = "#f43f5e";
      ctx.lineWidth = 2.6;
      ctx.setLineDash([7, 5]);
      ctx.beginPath();
      ctx.moveTo(this.cutLine.x0, this.cutLine.y0);
      ctx.lineTo(this.cutLine.x1, this.cutLine.y1);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  }

  renderOverlayOnly2d(editor, bodyState, renderCfg, selectedId, extra, bgHex, dark) {
    if (this.gl) {
      const bg = hexToRgb(bgHex, dark ? [0.07, 0.09, 0.16] : [0.92, 0.94, 0.98]);
      this.gl.clearColor(bg[0], bg[1], bg[2], 1.0);
      this.gl.clear(this.gl.COLOR_BUFFER_BIT | this.gl.DEPTH_BUFFER_BIT);
    }
    const ctx = this.octx;
    ctx.clearRect(0, 0, this.width, this.height);
    if (!this.gl) {
      ctx.fillStyle = bgHex;
      ctx.fillRect(0, 0, this.width, this.height);
    }

    if (renderCfg.show_grid !== false) {
      ctx.strokeStyle = dark ? "rgba(148,163,184,0.16)" : "rgba(71,85,105,0.16)";
      ctx.lineWidth = 1;
      for (let gx = -12; gx <= 12; gx++) {
        const a = this.projectPoint([gx, -6, 0], null);
        const b = this.projectPoint([gx, 10, 0], null);
        ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
      }
      for (let gy = -4; gy <= 10; gy++) {
        const a = this.projectPoint([-12, gy, 0], null);
        const b = this.projectPoint([12, gy, 0], null);
        ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
      }
      const glp = this.projectPoint([-12, 0, 0], null);
      const grp = this.projectPoint([12, 0, 0], null);
      ctx.strokeStyle = dark ? "#94a3b8" : "#334155";
      ctx.lineWidth = 2;
      ctx.beginPath(); ctx.moveTo(glp.x, glp.y); ctx.lineTo(grp.x, grp.y); ctx.stroke();
    }

    const pickItems = [];
    const stride = 19;
    for (let i = 0; i + stride - 1 < bodyState.length; i += stride) {
      const id = bodyState[i];
      const kind = bodyState[i + 1];
      if (kind === 0) continue;
      const pos = [bodyState[i + 2], bodyState[i + 3], bodyState[i + 4]];
      const q = [bodyState[i + 5], bodyState[i + 6], bodyState[i + 7], bodyState[i + 8]];
      const a = bodyState[i + 9];
      const b = bodyState[i + 10];
      const rgb = [bodyState[i + 12], bodyState[i + 13], bodyState[i + 14]];
      const fill = `rgb(${Math.round(rgb[0] * 255)},${Math.round(rgb[1] * 255)},${Math.round(rgb[2] * 255)})`;
      const sp = this.projectPoint(pos, null);
      pickItems.push({ id, x: sp.x, y: sp.y, z: 1, r: Math.max(12, a * this.ortho.zoom) });

      ctx.save();
      ctx.translate(sp.x, sp.y);
      const angle = Math.atan2(2 * (q[0] * q[3] + q[1] * q[2]), 1 - 2 * (q[2] * q[2] + q[3] * q[3]));
      ctx.rotate(-angle);
      ctx.fillStyle = fill;
      ctx.strokeStyle = id === selectedId ? "#f59e0b" : (dark ? "rgba(255,255,255,0.3)" : "rgba(15,23,42,0.28)");
      ctx.lineWidth = id === selectedId ? 2.6 : 1.2;
      if (kind === 2) {
        ctx.beginPath(); ctx.arc(0, 0, a * this.ortho.zoom, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
      } else if (kind === 1) {
        const w = a * 2 * this.ortho.zoom, h = b * 2 * this.ortho.zoom;
        ctx.fillRect(-w * 0.5, -h * 0.5, w, h); ctx.strokeRect(-w * 0.5, -h * 0.5, w, h);
      } else if (kind === 3 || kind === 4) {
        const w = a * 2 * this.ortho.zoom, h = (kind === 3 ? 2 * (a + b) : b) * this.ortho.zoom;
        ctx.fillRect(-w * 0.5, -h * 0.5, w, h); ctx.strokeRect(-w * 0.5, -h * 0.5, w, h);
      } else {
        const mesh = this.getMesh(editor, id);
        ctx.beginPath();
        for (const face of mesh.faces) {
          if (face.length < 3) continue;
          const v0 = mesh.verts[face[0]];
          ctx.moveTo(v0[0] * this.ortho.zoom, -v0[1] * this.ortho.zoom);
          for (let k = 1; k < face.length; k++) {
            const vk = mesh.verts[face[k]];
            ctx.lineTo(vk[0] * this.ortho.zoom, -vk[1] * this.ortho.zoom);
          }
          ctx.closePath();
        }
        ctx.fill(); ctx.stroke();
      }
      ctx.restore();
    }

    const water = extra.waterParticles || [];
    ctx.fillStyle = "rgba(56, 189, 248, 0.86)";
    for (let i = 0; i + 3 < water.length; i += 4) {
      const sp = this.projectPoint([water[i], water[i + 1], water[i + 2]], null);
      ctx.beginPath(); ctx.arc(sp.x, sp.y, Math.max(3, water[i + 3] * this.ortho.zoom), 0, Math.PI * 2); ctx.fill();
    }

    const soft = extra.softSurfaces || [];
    for (let i = 0; i + 11 < soft.length; i += 12) {
      const s0 = this.projectPoint([soft[i], soft[i + 1], soft[i + 2]], null);
      const s1 = this.projectPoint([soft[i + 3], soft[i + 4], soft[i + 5]], null);
      const s2 = this.projectPoint([soft[i + 6], soft[i + 7], soft[i + 8]], null);
      ctx.fillStyle = `rgb(${Math.round(soft[i + 9] * 255)},${Math.round(soft[i + 10] * 255)},${Math.round(soft[i + 11] * 255)})`;
      ctx.beginPath(); ctx.moveTo(s0.x, s0.y); ctx.lineTo(s1.x, s1.y); ctx.lineTo(s2.x, s2.y); ctx.closePath(); ctx.fill();
    }

    this.lastPicked = pickItems;
    const springs = extra.springs || [];
    for (let i = 0; i + 6 < springs.length; i += 7) {
      const pa = [springs[i], springs[i + 1], 0];
      const pb = [springs[i + 3], springs[i + 4], 0];
      const coils = 10, dx = pb[0] - pa[0], dy = pb[1] - pa[1];
      const len = Math.hypot(dx, dy) || 1, nx = -dy / len, ny = dx / len;
      ctx.strokeStyle = dark ? "#34d399" : "#0f766e";
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      for (let s = 0; s <= coils; s++) {
        const t = s / coils;
        const off = s === 0 || s === coils ? 0 : (s % 2 === 0 ? 0.14 : -0.14);
        const sp = this.projectPoint([pa[0] + dx * t + nx * off, pa[1] + dy * t + ny * off, 0], null);
        if (s === 0) ctx.moveTo(sp.x, sp.y);
        else ctx.lineTo(sp.x, sp.y);
      }
      ctx.stroke();
    }

    this.drawGizmosAndOverlays(ctx, renderCfg, selectedId, extra, null, dark);

    if (this.cutLine) {
      ctx.strokeStyle = "#f43f5e";
      ctx.lineWidth = 2.6;
      ctx.setLineDash([7, 5]);
      ctx.beginPath(); ctx.moveTo(this.cutLine.x0, this.cutLine.y0); ctx.lineTo(this.cutLine.x1, this.cutLine.y1); ctx.stroke();
      ctx.setLineDash([]);
    }
  }
}
