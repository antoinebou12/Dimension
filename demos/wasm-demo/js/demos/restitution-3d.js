// Balls on a painted floor in 3D, below a landscape that shows how high each place throws them.

import { View, colors, fade, mix } from "../view.js";
import { icon } from "../icons.js";
import { choice, stage } from "../ui.js";
import { drawBalls } from "../grains-3d.js";
import { Bounces, bounciness, layout } from "../bounce.js";

const SIZE = 4;
const CELLS = 32;
const SIDE = 6;
const BRUSH = 0.3;
/** Cells for one tile of the landscape. */
const COARSE = 2;
const TOOLS = [["turn", "turn", "Turn the view"], ["paint", "paint", "Paint the floor"], ["drop", "drop", "Drop a ball"]];

export function mount(root, wasm) {
  const { left, right, scale } = layout(root);
  const tool = choice(left, "What the pointer does", TOOLS.map(([id, name]) => [id, icon(name)]), "turn", () => {
    // While `busy` is set, dragging does not turn the view.
    view.busy = tool.value !== "turn";
    canvas.classList.toggle("paint", view.busy);
    canvas.classList.toggle("grab", !view.busy);
  });
  left.querySelectorAll("button").forEach((button, i) => {
    button.title = TOOLS[i][2];
    button.setAttribute("aria-label", TOOLS[i][2]);
  });
  const canvas = stage(left, "Balls that bounce on a floor with a colored map, in 3D", "tall grab");
  scale();
  const view = new View(canvas, { target: [SIZE / 2, 0.45, SIZE / 2], fit: [3.15, 2.05], yaw: 0.6, pitch: 0.4 });
  const bounces = new Bounces(right, wasm, {
    size: [SIZE, SIZE],
    cells: [CELLS, CELLS],
    floor: "hill",
    height: 1.6,
    chosen: (SIDE * SIDE + SIDE) / 2,
    drop(room, height, sideways) {
      const at = (i) => ((i + 0.5) * SIZE) / SIDE;
      for (let i = 0; i < SIDE * SIDE; i++) room.add(at(i % SIDE), at(Math.floor(i / SIDE)), height, sideways, 0.6 * sideways);
    },
  });
  const landscape = bounces.buttons.toggle("Show how high each place throws", true);
  let painting = false;

  /** The place on the floor below the pointer. */
  function floorAt(event) {
    const { origin, direction } = view.ray(event);
    const t = -origin[1] / direction[1];
    const [x, z] = [origin[0] + t * direction[0], origin[2] + t * direction[2]];
    return t > 0 && x >= 0 && x <= SIZE && z >= 0 && z <= SIZE ? [x, z] : null;
  }
  const paint = (event) => {
    const place = floorAt(event);
    if (place) bounces.room.paint(...place, BRUSH, bounces.brush.value);
  };
  canvas.addEventListener("pointerdown", (event) => {
    if (tool.value === "paint") {
      painting = true;
      canvas.setPointerCapture(event.pointerId);
      paint(event);
    } else if (tool.value === "drop") {
      const place = floorAt(event);
      if (place) bounces.add(...place, bounces.fall.value);
    } else {
      const area = canvas.getBoundingClientRect();
      const [mx, my] = [event.clientX - area.left, event.clientY - area.top];
      const away = bounces.balls.map(({ at }) => {
        const [x, y] = view.project(at);
        return Math.hypot(x - mx, y - my);
      });
      const nearest = Math.min(...away);
      if (nearest < 22) bounces.choose(away.indexOf(nearest));
    }
  });
  canvas.addEventListener("pointermove", (event) => painting && paint(event));
  const stop = () => (painting = false);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);

  function drawFloor(c, floor) {
    const side = SIZE + 0.12;
    const slab = [[-0.12, side], [side, side], [side, -0.12]].map(([x, z]) => [view.project([x, 0, z]), view.project([x, -0.1, z])]);
    c.fillStyle = mix(colors.shape, colors.ink, 0.25);
    c.beginPath();
    slab.forEach(([top]) => c.lineTo(top[0], top[1]));
    slab.reverse().forEach(([, low]) => c.lineTo(low[0], low[1]));
    c.fill();
    c.beginPath();
    for (const [x, z] of [[-0.12, -0.12], [side, -0.12], [side, side], [-0.12, side]]) c.lineTo(...view.project([x, 0, z]).slice(0, 2));
    c.fillStyle = mix(colors.shape, colors.stage, 0.35);
    c.fill();
    const corners = [];
    for (let j = 0; j <= CELLS; j++) for (let i = 0; i <= CELLS; i++) corners.push(view.project([(i * SIZE) / CELLS, 0, (j * SIZE) / CELLS]));
    c.lineWidth = 0.7;
    for (let j = 0; j < CELLS; j++) {
      for (let i = 0; i < CELLS; i++) {
        const k = j * (CELLS + 1) + i;
        c.beginPath();
        for (const n of [k, k + 1, k + CELLS + 2, k + CELLS + 1]) c.lineTo(corners[n][0], corners[n][1]);
        c.closePath();
        c.fillStyle = c.strokeStyle = bounciness(floor[j * CELLS + i]);
        c.fill();
        c.stroke();
      }
    }
  }

  /** A flat circle on the floor or above it. */
  function circle(c, [x, y, z], radius) {
    c.beginPath();
    for (let k = 0; k < 28; k++) {
      const angle = (k * Math.PI) / 14;
      const [px, py] = view.project([x + radius * Math.cos(angle), y, z + radius * Math.sin(angle)]);
      c.lineTo(px, py);
    }
    c.closePath();
  }

  /** The height e² h above each tile. */
  function drawLandscape(floor) {
    const n = CELLS / COARSE;
    const tile = SIZE / n;
    const heights = Array.from({ length: n * n }, (_, k) => {
      let sum = 0;
      for (let b = 0; b < COARSE; b++) for (let a = 0; a < COARSE; a++) sum += floor[(COARSE * Math.floor(k / n) + b) * CELLS + COARSE * (k % n) + a] ** 2;
      return (sum / COARSE ** 2) * bounces.fall.value;
    });
    const at = (i, j) => [(i + 0.5) * tile, heights[j * n + i], (j + 0.5) * tile];
    for (let j = 0; j + 1 < n; j++) {
      for (let i = 0; i + 1 < n; i++) {
        const share = (heights[j * n + i] + heights[(j + 1) * n + i + 1]) / 2 / bounces.fall.value;
        const color = bounciness(Math.sqrt(share));
        view.polygon([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], { fill: fade(color, 0.2), stroke: fade(color, 0.45), width: 0.7 });
      }
    }
  }

  function draw() {
    view.clear();
    const c = view.context;
    const { room, balls, chosen, trails } = bounces;
    const floor = room.floor();
    const { radius } = room;
    drawFloor(c, floor);
    for (const { x, z, age } of bounces.ripples()) {
      circle(c, [x, 0, z], radius * (0.6 + 2.2 * age));
      c.strokeStyle = fade(colors.stage, 1 - age);
      c.lineWidth = 3 * (1 - age);
      c.stroke();
    }
    for (const { at: [x, y, z] } of balls) {
      // The higher the ball, the wider and lighter is its shadow.
      const high = y - radius;
      for (const part of [1.25, 0.95, 0.65]) {
        circle(c, [x, 0, z], radius * part * (1 + 0.35 * high));
        c.fillStyle = `rgba(0, 0, 0, ${0.17 / (1 + 2.2 * high)})`;
        c.fill();
      }
    }
    const { tops } = balls[chosen];
    if (!bounces.sideways.value) {
      let above = -Infinity;
      tops.slice(0, 7).forEach(([x, y, z]) => {
        const low = y - radius;
        if (low < 0.05) return;
        circle(c, [x, low, z], 0.13);
        c.strokeStyle = colors.ink;
        c.lineWidth = 1.5;
        c.stroke();
        const line = view.project([x, low, z])[1];
        if (line - above < 15) return;
        above = line;
        view.text([x, low, z], `${low.toFixed(2)} m`, { dx: 16, dy: 4 });
      });
    } else {
      balls.forEach(({ e }, i) => view.path(trails[i] ?? [], fade(bounciness(e), 0.6), 2));
    }
    const flat = new Float64Array(balls.flatMap(({ at }) => [...at, radius, 0, 1, 0]));
    drawBalls(view, flat, (i) => bounciness(balls[i].e), { marks: false });
    const [px, py, , k] = view.project(balls[chosen].at);
    c.beginPath();
    c.arc(px, py, radius * k + 1.5, 0, 7);
    c.strokeStyle = colors.ink;
    c.lineWidth = 2.5;
    c.stroke();
    if (landscape.checked) drawLandscape(floor);
    view.flush();
  }

  bounces.start();
  return {
    redraw() {
      draw();
      bounces.draw();
    },
    frame(dt) {
      bounces.frame(dt);
      draw();
    },
  };
}
