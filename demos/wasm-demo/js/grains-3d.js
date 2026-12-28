// Hundreds of balls and the round walls around them, for the pages about grains in 3D.
//
// The balls come as seven numbers each: center, radius, and the direction of a mark on the surface.
// Each color is drawn once as a small picture, and all balls of this color are copies of it. That
// is much faster than drawing a shaded circle for each ball.

import { colors, mix } from "./view.js";

const SIZE = 64;
const pictures = new Map();

/** A shaded ball of this color, as a picture. */
function picture(color) {
  const key = `${color} ${colors.stage}`;
  let canvas = pictures.get(key);
  if (canvas) return canvas;
  if (pictures.size > 200) pictures.clear();
  canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE;
  const c = canvas.getContext("2d");
  const middle = SIZE / 2;
  const light = c.createRadialGradient(0.36 * SIZE, 0.3 * SIZE, 0, middle, middle, middle);
  light.addColorStop(0, mix(color, "#ffffff", 0.35));
  light.addColorStop(0.45, color);
  light.addColorStop(1, mix(color, "#000000", 0.34));
  c.beginPath();
  c.arc(middle, middle, middle - 1, 0, 7);
  c.fillStyle = light;
  c.fill();
  pictures.set(key, canvas);
  return canvas;
}

/**
 * Draws all balls, the farthest one first. `colorOf(i)` gives the color of each one, or null to
 * leave it out. `raise` moves all of them up.
 */
export function drawBalls(view, balls, colorOf, { marks = true, raise = 0 } = {}) {
  const { context: c } = view;
  const [sy, cy, sp, cp] = [Math.sin(view.yaw), Math.cos(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch)];
  const [tx, ty, tz] = view.target;
  // The same numbers as View.toView, without making an array for each ball.
  const count = balls.length / 7;
  const depths = new Float32Array(count);
  const order = new Uint32Array(count);
  let shown = 0;
  for (let i = 0; i < count; i++) {
    const [x, y, z] = [balls[7 * i] - tx, balls[7 * i + 1] + raise - ty, balls[7 * i + 2] - tz];
    depths[i] = sp * y + cp * (sy * x + cy * z);
    if (balls[7 * i + 1] > -0.5) order[shown++] = i;
  }
  const sorted = order.subarray(0, shown).sort((a, b) => depths[a] - depths[b]);
  for (const i of sorted) {
    const color = colorOf(i, depths[i]);
    if (!color) continue;
    const k = 7 * i;
    const [x, y, z] = [balls[k] - tx, balls[k + 1] + raise - ty, balls[k + 2] - tz];
    const scale = (view.scale * view.far) / (view.far - depths[i]);
    const px = view.width / 2 + (cy * x - sy * z) * scale;
    const py = view.height / 2 - (cp * y - sp * (sy * x + cy * z)) * scale;
    const r = balls[k + 3] * scale;
    c.drawImage(picture(color), px - r, py - r, 2 * r, 2 * r);
    if (!marks) continue;
    // A mark on the side that faces you, so that you can see a ball turn.
    const [mx, my, mz] = [balls[k + 4], balls[k + 5], balls[k + 6]];
    const front = sp * my + cp * (sy * mx + cy * mz);
    if (front < 0.15) continue;
    c.beginPath();
    c.ellipse(px + 0.86 * r * (cy * mx - sy * mz), py - 0.86 * r * (cp * my - sp * (sy * mx + cy * mz)), 0.2 * r, 0.2 * r, 0, 0, 7);
    c.fillStyle = mix(color, colors.ink, 0.55);
    c.fill();
  }
}

/** A circle around the vertical axis. `part` is "back", "front" or "all" of it. */
export function ring(view, radius, height, color, { width = 1.5, part = "all", fill, dash = [] } = {}) {
  const { context: c } = view;
  const steps = 48;
  // At this angle, a point of the circle is as close to the eye as possible.
  const near = Math.PI / 2 - view.yaw;
  const [from, to] = { all: [0, 2 * Math.PI], front: [near - Math.PI / 2, near + Math.PI / 2], back: [near + Math.PI / 2, near + 1.5 * Math.PI] }[part];
  c.beginPath();
  for (let i = 0; i <= steps; i++) {
    const angle = from + ((to - from) * i) / steps;
    const [x, y] = view.project([radius * Math.cos(angle), height, radius * Math.sin(angle)]);
    if (i) c.lineTo(x, y);
    else c.moveTo(x, y);
  }
  if (fill) {
    c.fillStyle = fill;
    c.fill();
  }
  c.setLineDash(dash);
  c.strokeStyle = color;
  c.lineWidth = width;
  c.lineCap = c.lineJoin = "round";
  c.stroke();
  c.setLineDash([]);
}

/** The two lines at the left and at the right where you look along a round wall. */
export function outline(view, points, color, width = 2) {
  const { context: c } = view;
  for (const side of [-1, 1]) {
    const [ax, az] = [side * Math.cos(view.yaw), -side * Math.sin(view.yaw)];
    c.beginPath();
    points.forEach(([radius, height], i) => {
      const [x, y] = view.project([ax * radius, height, az * radius]);
      if (i) c.lineTo(x, y);
      else c.moveTo(x, y);
    });
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineCap = c.lineJoin = "round";
    c.stroke();
  }
}

/**
 * Runs a simulation in frames of 1/60 s, also on a screen that is faster or slower. `speed` is how
 * much of a second passes in it during a real one. Returns a function for `frame(dt)`, which says
 * how many frames it computed.
 */
export function runner(advance, watch, speed) {
  const FRAME = 1 / 60;
  let spare = 0;
  return (dt) => {
    spare = Math.min(spare + dt, 2 * FRAME);
    const count = Math.round(spare / FRAME);
    spare -= count * FRAME;
    if (count) {
      watch.run(() => {
        for (let i = 0; i < count; i++) advance(speed * FRAME);
      });
    }
    return count;
  };
}
