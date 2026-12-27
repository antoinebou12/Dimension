// A basin of water in 3D that the pointer stirs, with balls that float or sink.

import { View, LIGHT, colors, fade, mix } from "../view.js";
import { Stopwatch, controls, digits, h, readouts, stage } from "../ui.js";

const [CELLS, SPACING, DEPTH] = [100, 0.02, 0.6];
const SIZE = CELLS * SPACING;
/** The picture has one corner for this many columns. */
const COARSE = 2;
const FRAME = 1 / 60;
const HAND = 0.13;
/** Meters that a hand can move in one picture. */
const REACH = 0.03;
const SHADES = 48;
const MOST = 8;
const centimeters = (x) => `${(100 * x).toFixed(1)} cm`;

export function mount(root, { BasinLab, floatingDepth }) {
  const canvas = stage(root, "A basin of water with floating balls. Stir the water or move a ball with the pointer. Drag beside the basin to turn the view.", "tall");
  const bar = controls(root);
  const density = bar.slider("Density of the next ball", { min: 0.05, max: 3, step: 0.05, value: 0.3, format: (v) => `${digits(v)} × water` });
  const drop = bar.button("Drop a ball", () => add(density.value));
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { columns: "Columns of water", volume: "Volume of water", speed: "Speed of long waves", time: "Computing time for a picture" });
  const rows = h("tbody");
  root.append(h("div", { style: "overflow-x: auto" }, h("table", {},
    h("thead", {}, h("tr", {}, ...["Ball", "Density", "Below the water", "By Archimedes"].map((name) => h("th", {}, name)))), rows)));
  const view = new View(canvas, { target: [SIZE / 2, 0.42, SIZE / 2], fit: [1.6, 1.02], yaw: 0.6, pitch: 0.5 });
  const watch = new Stopwatch();
  let lab = null;
  let balls = [];
  let held = null;

  function restart() {
    lab?.free();
    lab = new BasinLab(CELLS, CELLS, SPACING, DEPTH, 0.4);
    // The first ball is the hand that stirs. Without a pointer, it waits far above the water.
    lab.addBall(0, 9, 0, HAND, 1);
    lab.place(0, SIZE / 2, 9, SIZE / 2);
    balls = [null];
    rows.replaceChildren();
    held = null;
    watch.value = 0;
    [0.15, 0.5, 0.9, 2.5].forEach(add);
    numbers.set({ columns: (CELLS * CELLS).toLocaleString("en-US"), speed: `${digits(lab.waveSpeed())} m/s` });
  }

  function add(rho) {
    const i = balls.length;
    const [x, z] = [[0.5, 0.55], [1.45, 0.6], [0.6, 1.45], [1.45, 1.4], [1, 1], [0.4, 1], [1.6, 1], [1, 0.4]][(i - 1) % MOST];
    const radius = rho > 1 ? 0.13 : 0.17;
    lab.addBall(x, 0.85 + 0.12 * ((i - 1) % 4), z, radius, rho);
    const now = h("td", { "data-value": `sunk-${i}` }, "…");
    const color = ["s2", "s3", "shape", "muted"][(i - 1) % 4];
    rows.append(h("tr", {},
      h("td", { style: "white-space: nowrap" }, h("i", { class: "key", style: `background: var(--${color})` }), String(i)),
      h("td", {}, digits(rho)), now,
      h("td", { "data-value": `depth-${i}` }, rho >= 1 ? "sinks" : centimeters(floatingDepth(radius, rho)))));
    balls.push({ radius, rho, color, now });
    drop.disabled = balls.length > MOST;
  }

  /** Where the pointer meets the surface of the calm water. */
  function onWater(e) {
    const { origin, direction } = view.ray(e);
    const t = (DEPTH - origin[1]) / direction[1];
    const [x, z] = [origin[0] + t * direction[0], origin[2] + t * direction[2]];
    return t > 0 && x > 0 && x < SIZE && z > 0 && z < SIZE ? [x, z] : null;
  }

  canvas.addEventListener("pointerdown", (e) => {
    const box = canvas.getBoundingClientRect();
    const flat = lab.balls();
    const at = (i) => [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
    let ball = 0;
    for (let i = 1; i < balls.length; i++) {
      const [x, y, , k] = view.project(at(i));
      if (Math.hypot(e.clientX - box.left - x, e.clientY - box.top - y) < balls[i].radius * k) ball = i;
    }
    const water = onWater(e);
    if (!ball && !water) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    held = ball ? { ball, target: at(ball) } : { ball, target: [water[0], DEPTH, water[1]] };
    // The hand starts above the water and goes in.
    if (!ball) lab.place(0, water[0], DEPTH + HAND, water[1]);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!held || held.leaves) {
      canvas.style.cursor = onWater(e) ? "grab" : "";
      return;
    }
    if (held.ball) {
      held.target = view.unproject(e, held.target);
    } else {
      const water = onWater(e);
      if (water) held.target = [water[0], DEPTH, water[1]];
    }
  });
  const letGo = () => {
    view.busy = false;
    if (held?.ball) {
      lab.release(held.ball);
      held = null;
    } else if (held) {
      // The hand leaves the water slowly, so that the hole can close.
      held.leaves = true;
      held.target = [held.target[0], DEPTH + 2 * HAND, held.target[2]];
    }
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function move() {
    if (held) {
      const flat = lab.balls();
      const from = [flat[3 * held.ball], flat[3 * held.ball + 1], flat[3 * held.ball + 2]];
      const way = held.target.map((x, k) => x - from[k]);
      const part = Math.min(1, REACH / (Math.hypot(...way) || 1));
      const radius = held.ball ? balls[held.ball].radius : HAND;
      const to = from.map((x, k) => x + part * way[k]).map((x, k) => (k === 1 ? Math.max(radius, x) : Math.max(radius, Math.min(SIZE - radius, x))));
      lab.hold(held.ball, ...to, FRAME);
      if (held.leaves && part === 1) {
        lab.place(0, SIZE / 2, 9, SIZE / 2);
        held = null;
      }
    }
    watch.run(() => lab.step(FRAME));
  }

  function draw() {
    const heights = lab.heights();
    const flat = lab.balls();
    view.clear();
    const n = CELLS / COARSE;
    const side = SIZE / n;
    // The height at the corners of the picture, and at the walls the height of the last column.
    const height = (i, j) => {
      const [x, z] = [i, j].map((k) => Math.max(0, Math.min(CELLS - 1, k * COARSE)));
      return heights[z * CELLS + x];
    };
    const corner = (i, j) => [i * side, height(i, j), j * side];
    const projected = [];
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) projected.push(view.project(corner(i, j)));

    const base = [[0, 0, 0], [SIZE, 0, 0], [SIZE, 0, SIZE], [0, 0, SIZE]];
    view.polygon(base, { fill: mix(colors.stage, colors.s1, 0.35), stroke: colors.shape, lift: -1e3 });
    const surface = Array.from({ length: SHADES }, (_, i) => {
      const t = i / (SHADES - 1);
      return fade(t < 0.5 ? mix(colors.s1, "#000000", 0.45 * (1 - 2 * t)) : mix(colors.s1, "#ffffff", 0.75 * (2 * t - 1)), 0.78);
    });
    for (let j = 0; j < n; j++) {
      for (let i = 0; i < n; i++) {
        const corners = [j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i].map((k) => projected[k]);
        const slopeX = (height(i + 1, j) + height(i + 1, j + 1) - height(i, j) - height(i, j + 1)) / (2 * side);
        const slopeZ = (height(i, j + 1) + height(i + 1, j + 1) - height(i, j) - height(i + 1, j)) / (2 * side);
        // Light on the slope, compared to the light on calm water.
        const lit = (LIGHT[1] - LIGHT[0] * slopeX - LIGHT[2] * slopeZ) / Math.hypot(slopeX, 1, slopeZ) - LIGHT[1];
        const fill = surface[Math.max(0, Math.min(SHADES - 1, Math.round((0.5 + 1.6 * lit) * (SHADES - 1))))];
        view.push((corners[0][2] + corners[2][2]) / 2, (c) => {
          c.beginPath();
          c.moveTo(corners[0][0], corners[0][1]);
          for (let k = 1; k < 4; k++) c.lineTo(corners[k][0], corners[k][1]);
          c.closePath();
          c.fillStyle = fill;
          c.fill();
        });
      }
    }
    // The two walls in front, cut open.
    const steps = Array.from({ length: n + 1 }, (_, i) => i);
    const walls = [
      [[-1, 0, 0], steps.map((k) => corner(0, k))], [[1, 0, 0], steps.map((k) => corner(n, k))],
      [[0, 0, -1], steps.map((k) => corner(k, 0))], [[0, 0, 1], steps.map((k) => corner(k, n))],
    ];
    for (const [normal, top] of walls) {
      if (view.toView(normal.map((x, k) => x + view.target[k]))[2] <= 0) continue;
      const [first, last] = [top[0], top.at(-1)];
      view.polygon([...top, [last[0], 0, last[2]], [first[0], 0, first[2]]], { fill: fade(colors.s1, 0.3), lift: 1e3 });
    }
    view.wireBox([0, 0, 0], [SIZE, 0.85, SIZE], colors.shape, 1.5, { lift: -500 });
    for (let i = 1; i < balls.length; i++) {
      const at = [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
      view.ball(at, balls[i].radius, colors[balls[i].color]);
      view.text([at[0], at[1] + balls[i].radius, at[2]], String(i), { dx: 0, dy: -5, align: "center" });
    }
    if (held && !held.ball) view.ball([flat[0], flat[1], flat[2]], HAND, colors.ink, { alpha: 0.35 });
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      move();
      draw();
      numbers.set({ volume: `${(1000 * lab.volume()).toFixed(0)} liters`, time: `${digits(watch.value, 2)} ms` });
      balls.forEach((ball, i) => {
        if (!ball) return;
        const text = centimeters(lab.sunkDepth(i));
        if (ball.now.textContent !== text) ball.now.textContent = text;
      });
      view.dirty = false;
    },
  };
}
