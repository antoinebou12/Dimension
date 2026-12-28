// Fast depth-sorted 3D particle cloud renderer using cached radial-gradient sprites.

import { colors, fade, mix } from "./view.js";

const SPRITE_SIZE = 48;
const cache = new Map();

function sprite(color) {
  const key = `${color}|${colors.stage}`;
  let img = cache.get(key);
  if (img) return img;
  if (cache.size > 160) cache.clear();
  img = document.createElement("canvas");
  img.width = img.height = SPRITE_SIZE;
  const c = img.getContext("2d");
  const mid = SPRITE_SIZE / 2;
  const grad = c.createRadialGradient(0.35 * SPRITE_SIZE, 0.3 * SPRITE_SIZE, 0, mid, mid, mid);
  grad.addColorStop(0, mix(color, "#ffffff", 0.42));
  grad.addColorStop(0.5, color);
  grad.addColorStop(1, mix(color, "#000000", 0.38));
  c.beginPath();
  c.arc(mid, mid, mid - 1, 0, 7);
  c.fillStyle = grad;
  c.fill();
  cache.set(key, img);
  return img;
}

/**
 * Draws a translucent glass box floor and walls from `(0, 0, 0)` to `[w, h, d]`.
 * Call once with `"back"` before particles and once with `"front"` after.
 */
export function drawGlassBox(view, [w, h, d], phase) {
  const c = view.context;
  const pts = [
    [0, 0, 0], [w, 0, 0], [w, 0, d], [0, 0, d],
    [0, h, 0], [w, h, 0], [w, h, d], [0, h, d],
  ].map((p) => view.project(p));

  const edge = (a, b, stroke, width = 1.2) => {
    c.beginPath();
    c.moveTo(pts[a][0], pts[a][1]);
    c.lineTo(pts[b][0], pts[b][1]);
    c.strokeStyle = stroke;
    c.lineWidth = width;
    c.stroke();
  };

  if (phase === "back") {
    c.beginPath();
    c.moveTo(pts[0][0], pts[0][1]);
    c.lineTo(pts[1][0], pts[1][1]);
    c.lineTo(pts[2][0], pts[2][1]);
    c.lineTo(pts[3][0], pts[3][1]);
    c.closePath();
    c.fillStyle = mix(colors.stage, colors.shape, 0.25);
    c.fill();
    for (const [a, b] of [[0, 1], [1, 2], [2, 3], [3, 0], [0, 4], [1, 5], [2, 6], [3, 7]]) {
      edge(a, b, fade(colors.shape, 0.55), 1.0);
    }
  } else {
    for (const [a, b] of [[4, 5], [5, 6], [6, 7], [7, 4]]) {
      edge(a, b, fade(colors.ink, 0.28), 1.15);
    }
  }
}

let depthsBuf = new Float32Array(0);
let orderBuf = new Uint32Array(0);

/**
 * Draws a flat `[x, y, z, ...]` cloud of spheres sorted back to front.
 * `colorOf(i, depth)` returns a CSS hex color string or `null` to skip particle `i`.
 */
export function drawCloud(view, places, radius, colorOf) {
  const count = Math.floor(places.length / 3);
  if (count === 0) return;
  if (depthsBuf.length < count) {
    depthsBuf = new Float32Array(count);
    orderBuf = new Uint32Array(count);
  }
  const c = view.context;
  const [sy, cy, sp, cp] = [Math.sin(view.yaw), Math.cos(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch)];
  const [tx, ty, tz] = view.target;
  for (let i = 0; i < count; i++) {
    const x = places[3 * i] - tx;
    const y = places[3 * i + 1] - ty;
    const z = places[3 * i + 2] - tz;
    depthsBuf[i] = sp * y + cp * (sy * x + cy * z);
    orderBuf[i] = i;
  }
  const sorted = orderBuf.subarray(0, count);
  sorted.sort((a, b) => depthsBuf[a] - depthsBuf[b]);

  for (let idx = 0; idx < count; idx++) {
    const i = sorted[idx];
    const col = colorOf(i, depthsBuf[i]);
    if (!col) continue;
    const x = places[3 * i] - tx;
    const y = places[3 * i + 1] - ty;
    const z = places[3 * i + 2] - tz;
    const scale = (view.scale * view.far) / Math.max(0.05, view.far - depthsBuf[i]);
    const px = view.width / 2 + (cy * x - sy * z) * scale;
    const py = view.height / 2 - (cp * y - sp * (sy * x + cy * z)) * scale;
    const r = Math.max(1.5, radius * scale);
    c.drawImage(sprite(col), px - r, py - r, 2 * r, 2 * r);
  }
}
