// Interactive 4-point persistent manifold contact reduction demo.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["box-face", "Box face (16 pts)"],
  ["l-bracket", "L-bracket"],
  ["gear-ring", "Gear ring"],
  ["noisy-patch", "Noisy cloud"],
];

export function mount(root, { reduceContactsJson }) {
  const pick = choice(root, "Contact patch", PRESETS, "gear-ring", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "2D contact plane showing all raw points, full convex hull, reduced 4-point quad, and draggable load center.", "square");
  canvas.style.cursor = "crosshair";
  const say = caption(right);
  const stats = readouts(right, {
    kept: "Kept / Raw",
    hull: "Full hull area",
    quad: "4-point area",
    retained: "Support retained",
    stable: "Load balance",
  });
  const bar = controls(right);
  const stepSlider = bar.slider("Algorithm step", { min: 1, max: 4, value: 4, format: (v) => `P0..P${v - 1}` }, () => draw());
  bar.button("Center load", () => { load = [0, 0]; update(); });

  const view = new View(canvas, { flat: true });
  let load = [0, 0];
  let data = null;

  const moveLoad = (e) => {
    const r = canvas.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width - 0.5) * 2.4;
    const y = (0.5 - (e.clientY - r.top) / r.height) * 2.4;
    load = [Math.max(-1.05, Math.min(1.05, x)), Math.max(-1.05, Math.min(1.05, y))];
    update();
  };
  canvas.addEventListener("pointerdown", (e) => { canvas.setPointerCapture(e.pointerId); moveLoad(e); });
  canvas.addEventListener("pointermove", (e) => { if (canvas.hasPointerCapture(e.pointerId)) moveLoad(e); });

  function update() {
    data = JSON.parse(reduceContactsJson(pick.value, load[0], load[1]));
    stats.set({
      kept: `${data.selected.length} / ${data.points.length}`,
      hull: digits(data.full_area, 3),
      quad: digits(data.reduced_area, 3),
      retained: `${data.retained_pct.toFixed(1)}%`,
      stable: data.supported ? "Stable (inside quad)" : "Tipping torque!",
    });
    say(data.supported
      ? "Load center lies inside the 4-point support quad. Drag the red cross outside to test tipping."
      : "Warning: load center moved outside the reduced 4-point polygon so the body will tip.");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const sx = (x) => w * 0.5 + x * (Math.min(w, ht) * 0.42);
    const sy = (y) => ht * 0.5 - y * (Math.min(w, ht) * 0.42);

    // Subtle axes.
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(0, sy(0)); c.lineTo(w, sy(0));
    c.moveTo(sx(0), 0); c.lineTo(sx(0), ht);
    c.stroke();

    // Full convex hull (dashed gray).
    if (data.hull.length >= 3) {
      c.save();
      c.setLineDash([5, 4]);
      c.beginPath();
      data.hull.forEach((p, i) => (i === 0 ? c.moveTo(sx(p[0]), sy(p[1])) : c.lineTo(sx(p[0]), sy(p[1]))));
      c.closePath();
      c.fillStyle = "rgba(100, 116, 139, 0.08)";
      c.fill();
      c.strokeStyle = "#64748b";
      c.lineWidth = 1.5;
      c.stroke();
      c.restore();
    }

    // Reduced polygon up to active step.
    const k = stepSlider.value;
    const chosen = data.selected.slice(0, k).map((i) => data.points[i]);
    if (chosen.length >= 2) {
      c.beginPath();
      const poly = k === 4 ? data.quad : chosen;
      poly.forEach((p, i) => (i === 0 ? c.moveTo(sx(p[0]), sy(p[1])) : c.lineTo(sx(p[0]), sy(p[1]))));
      if (poly.length >= 3) c.closePath();
      c.fillStyle = "rgba(37, 99, 235, 0.16)";
      if (poly.length >= 3) c.fill();
      c.strokeStyle = "#2563eb";
      c.lineWidth = 2.4;
      c.stroke();
    }

    // Raw contact points sized by penetration depth.
    data.points.forEach((p) => {
      c.beginPath();
      c.arc(sx(p[0]), sy(p[1]), 3.5 + p[2] * 90, 0, Math.PI * 2);
      c.fillStyle = "rgba(100, 116, 139, 0.45)";
      c.fill();
    });

    // Selected support points P0..P3.
    const labels = ["P0 deepest", "P1 farthest", "P2 max tri", "P3 max quad"];
    chosen.forEach((p, idx) => {
      c.beginPath();
      c.arc(sx(p[0]), sy(p[1]), 7.5, 0, Math.PI * 2);
      c.fillStyle = idx === 0 ? "#f97316" : "#2563eb";
      c.fill();
      c.strokeStyle = "#fff";
      c.lineWidth = 1.8;
      c.stroke();
      c.fillStyle = colors.ink;
      c.font = "600 11px system-ui, sans-serif";
      c.fillText(labels[idx], sx(p[0]) + 10, sy(p[1]) + 4);
    });

    // Load center cross.
    const lx = sx(load[0]), ly = sy(load[1]);
    c.strokeStyle = data.supported ? "#16a34a" : "#ef4444";
    c.lineWidth = 2.6;
    c.beginPath();
    c.moveTo(lx - 7, ly - 7); c.lineTo(lx + 7, ly + 7);
    c.moveTo(lx + 7, ly - 7); c.lineTo(lx - 7, ly + 7);
    c.stroke();
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
