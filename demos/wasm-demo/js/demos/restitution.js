// Balls on a floor from the side, with a mark for the top of each flight.

import { View, colors, fade, mix } from "../view.js";
import { stage } from "../ui.js";
import { Bounces, bounciness, layout } from "../bounce.js";

const WIDTH = 4;
const CELLS = 64;
const DEEP = 0.16;
const BRUSH = 0.16;

export function mount(root, wasm) {
  const { left, right, scale } = layout(root);
  const canvas = stage(left, "Balls that bounce on a floor in four colors, seen from the side. Drag on the floor to paint it.", "paint");
  scale();
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, 0.98, 0], fit: [2.08, 1.25] });
  const bounces = new Bounces(right, wasm, {
    size: [WIDTH, 1],
    cells: [CELLS, 1],
    floor: "zones",
    height: 1.8,
    chosen: 0,
    drop(room, height, sideways) {
      for (let i = 0; i < 4; i++) room.add(0.5 + i, 0.5, height, i < 2 ? sideways : -sideways, 0);
    },
  });
  let painting = false;

  const paint = (event) => {
    const [x] = view.unproject(event);
    bounces.room.paint(x, 0.5, BRUSH, bounces.brush.value);
  };
  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = view.unproject(event);
    if (y < 0.03) {
      painting = true;
      canvas.setPointerCapture(event.pointerId);
      paint(event);
      return;
    }
    const near = bounces.balls.findIndex(({ at }) => Math.hypot(at[0] - x, at[1] - y) < 0.2);
    if (near >= 0) bounces.choose(near);
    else if (x > 0 && x < WIDTH) bounces.add(x, 0.5, Math.min(y, 2) - bounces.room.radius);
  });
  canvas.addEventListener("pointermove", (event) => painting && paint(event));
  const stop = () => (painting = false);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);

  function draw() {
    view.clear();
    const { room, balls, chosen, trails } = bounces;
    const cell = WIDTH / CELLS;
    const floor = room.floor();
    // Cells with the same color go together, and get one number.
    for (let i = 0, start = 0; i < CELLS; i++) {
      if (i + 1 < CELLS && Math.abs(floor[i + 1] - floor[i]) < 1e-9) continue;
      const [a, b] = [start * cell, (i + 1) * cell];
      const color = bounciness(floor[i]);
      view.polygon([[a, 0, 0], [b, 0, 0], [b, -DEEP, 0], [a, -DEEP, 0]], { fill: color, stroke: color, width: 0.5, lift: -5 });
      if (b - a > 0.45) view.text([(a + b) / 2, -DEEP / 2, 0], `e = ${floor[i].toFixed(2)}`, { dx: 0, dy: 5, align: "center" });
      start = i + 1;
    }
    view.line([0, 0, 0], [WIDTH, 0, 0], colors.ink, 1.5);
    for (const { x, e, age } of bounces.ripples()) {
      const half = room.radius * (0.7 + 2 * age);
      view.line([x - half, 0, 0], [x + half, 0, 0], fade(bounciness(e), 1 - age), 7 * (1 - age));
    }

    balls.forEach(({ at, e, tops }, i) => {
      const color = bounciness(e);
      const picked = i === chosen;
      view.path((trails[i] ?? []).map(([x, y]) => [x, y, 0]), fade(color, 0.35), 3, { lift: -2 });
      tops.slice(0, 12).forEach(([x, y], n) => {
        const low = y - room.radius;
        if (low < 0.02) return;
        const half = picked ? 0.2 : 0.14;
        view.line([x - half, low, 0], [x + half, low, 0], picked ? colors.ink : fade(colors.muted, 0.7), picked ? 2 : 1.5, { lift: -1 });
        // The numbers of the first few heights, as long as there is room between them.
        const above = tops[n - 1]?.[1] ?? Infinity;
        if (picked && above - y > 0.09) view.text([x + half, low, 0], `${low.toFixed(2)} m`, { dx: 5, dy: 4 });
      });
      view.ball([at[0], at[1], 0], room.radius, mix(color, colors.stage, 0.05));
      const [x, y, , k] = view.project([at[0], at[1], 0]);
      view.push(1, (c) => {
        c.beginPath();
        c.arc(x, y, room.radius * k, 0, 7);
        c.strokeStyle = picked ? colors.ink : fade(colors.ink, 0.45);
        c.lineWidth = picked ? 2.5 : 1;
        c.stroke();
      });
    });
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
