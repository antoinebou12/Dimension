// Small vector helpers. Vectors are [x, y, z], quaternions [w, x, y, z].

export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const scale = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
export const mulAdd = (a, b, s) => [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
export const length = (a) => Math.hypot(a[0], a[1], a[2]);
export const normalize = (a) => scale(a, 1 / (length(a) || 1));
export const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));

export function rotate(q, v) {
  const [w, x, y, z] = q;
  const t = scale(cross([x, y, z], v), 2);
  return add(mulAdd(v, t, w), cross([x, y, z], t));
}

export function axisAngle(axis, angle) {
  const [x, y, z] = scale(normalize(axis), Math.sin(angle / 2));
  return [Math.cos(angle / 2), x, y, z];
}

export function multiply(a, b) {
  return [
    a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
    a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
    a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
    a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
  ];
}

/** Splits a flat array into vectors. */
export function vectors(flat, start = 0, count = (flat.length - start) / 3) {
  const out = [];
  for (let i = 0; i < count; i++) {
    const k = start + 3 * i;
    out.push([flat[k], flat[k + 1], flat[k + 2]]);
  }
  return out;
}

/** Convex hull of 2D points, counterclockwise. */
export function hull2d(points) {
  const p = points.map((a) => [a[0], a[1]]).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const turn = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (list) => {
    const out = [];
    for (const q of list) {
      while (out.length > 1 && turn(out.at(-2), out.at(-1), q) <= 1e-9) out.pop();
      out.push(q);
    }
    out.pop();
    return out;
  };
  return [...half(p), ...half([...p].reverse())];
}
