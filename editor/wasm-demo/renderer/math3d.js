// Zero-dependency 3D math helpers, projection matrices (OpenGL [-1,1] and WebGPU [0,1]),
// and unit primitive meshes shared by WebGPU, WebGL2, and 2D overlay backends.

export const UNIT_CUBE_VERTS = [
  [-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1],
  [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1],
];

export const UNIT_CUBE_FACES = [
  [0, 3, 2, 1], [4, 5, 6, 7],
  [0, 1, 5, 4], [2, 3, 7, 6],
  [0, 4, 7, 3], [1, 2, 6, 5],
];

export const UNIT_CUBE_MESH = { verts: UNIT_CUBE_VERTS, faces: UNIT_CUBE_FACES };

export function normalize(v) {
  const len = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / len, v[1] / len, v[2] / len];
}

export function cross(a, b) {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
}

export function dot(a, b) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

export function rotateQuat(q, v) {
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

// Column-major perspective matrix mapping view Z into OpenGL clip Z in [-1, 1].
export function makePerspectiveGl(fovY, aspect, near, far) {
  const f = 1 / Math.tan(fovY * 0.5);
  const nf = 1 / (near - far);
  return new Float32Array([
    f / aspect, 0, 0, 0,
    0, f, 0, 0,
    0, 0, (far + near) * nf, -1,
    0, 0, 2 * far * near * nf, 0,
  ]);
}

// Column-major perspective matrix mapping view Z into WebGPU clip Z in [0, 1].
export function makePerspectiveWebGpu(fovY, aspect, near, far) {
  const f = 1 / Math.tan(fovY * 0.5);
  const nf = 1 / (near - far);
  return new Float32Array([
    f / aspect, 0, 0, 0,
    0, f, 0, 0,
    0, 0, far * nf, -1,
    0, 0, far * near * nf, 0,
  ]);
}

export function makeLookAt(eye, target, up) {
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

export function mulMat4(a, b) {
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

export function hexToRgb(hex, fallback = [0.93, 0.95, 0.98]) {
  if (typeof hex !== "string" || !hex.startsWith("#") || hex.length !== 7) return fallback;
  return [
    parseInt(hex.slice(1, 3), 16) / 255,
    parseInt(hex.slice(3, 5), 16) / 255,
    parseInt(hex.slice(5, 7), 16) / 255,
  ];
}

export function makeSphereMesh(latBands = 10, lonBands = 16) {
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

export function makeCylinderMesh(segs = 18) {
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

export const SPHERE_MESH = makeSphereMesh(10, 16);
export const LOW_SPHERE_MESH = makeSphereMesh(6, 10);
export const CYL_MESH = makeCylinderMesh(18);
