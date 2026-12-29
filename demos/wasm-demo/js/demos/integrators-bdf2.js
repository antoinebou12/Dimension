// Stiff ODE comparison: Explicit Euler & RK4 vs Implicit Euler (BDF1), Trapezoidal, and BDF2.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const SERIES = [
  { key: "exact", label: "Exact", color: "#0f172a", dash: [4, 3], width: 2.2 },
  { key: "euler", label: "Euler", color: "#ef4444", dash: [], width: 1.6 },
  { key: "rk4", label: "RK4", color: "#f97316", dash: [], width: 1.8 },
  { key: "bdf1", label: "BDF1", color: "#8b5cf6", dash: [], width: 2.0 },
  { key: "trap", label: "Trapezoidal", color: "#0d9488", dash: [], width: 2.0 },
  { key: "bdf2", label: "BDF2", color: "#2563eb", dash: [], width: 2.5 },
];

export function mount(root, { stiffCompareJson }) {
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Trajectories of explicit and implicit ODE solvers on a stiff Prothero-Robinson equation.", "wide");
  const say = caption(right);
  const stats = readouts(right, {
    product: "Stiffness h * lambda",
    euler: "Euler max err",
    rk4: "RK4 max err",
    bdf1: "BDF1 max err",
    bdf2: "BDF2 max err",
  });
  const bar = controls(right);
  const lam = bar.slider("Stiffness lambda", { min: 5, max: 120, value: 50, format: (v) => String(v) }, () => update());
  const dt = bar.slider("Step size h", { min: 2, max: 20, value: 8, format: (v) => (v / 100).toFixed(2) }, () => update());
  const showExplicit = bar.toggle("Show explicit (Euler, RK4)", true, () => draw());

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    const hVal = dt.value / 100;
    const lamVal = lam.value;
    data = JSON.parse(stiffCompareJson(lamVal, hVal, 40));
    const fmt = (tr) => (tr.exploded ? "Exploded" : tr.max_err.toFixed(4));
    stats.set({
      product: (hVal * lamVal).toFixed(2),
      euler: fmt(data.euler),
      rk4: fmt(data.rk4),
      bdf1: fmt(data.bdf1),
      bdf2: fmt(data.bdf2),
    });
    say(data.euler.exploded
      ? "Explicit solvers exceed their stability region and blow up. BDF2 stays rock solid and tracks the exact curve closely."
      : "Inside the explicit stability limit all solvers stay bounded; raise lambda or h to expose explicit blow-up.");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const pad = { l: 46, r: 16, t: 28, b: 30 };
    const pw = w - pad.l - pad.r;
    const ph = ht - pad.t - pad.b;
    const tMax = data.times[data.times.length - 1];
    const yMin = -1.6, yMax = 2.1;
    const sx = (t) => pad.l + (t / tMax) * pw;
    const sy = (y) => pad.t + ph - ((y - yMin) / (yMax - yMin)) * ph;

    // Axes & zero line.
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(pad.l, pad.t); c.lineTo(pad.l, pad.t + ph); c.lineTo(w - pad.r, pad.t + ph);
    c.moveTo(pad.l, sy(0)); c.lineTo(w - pad.r, sy(0));
    c.stroke();

    c.save();
    c.beginPath();
    c.rect(pad.l, pad.t, pw, ph);
    c.clip();

    for (const s of SERIES) {
      if (!showExplicit.checked && (s.key === "euler" || s.key === "rk4")) continue;
      const ys = s.key === "exact" ? data.exact : data[s.key].values;
      c.save();
      c.strokeStyle = s.key === "exact" ? colors.ink : s.color;
      c.lineWidth = s.width;
      c.setLineDash(s.dash);
      c.beginPath();
      for (let i = 0; i < data.times.length; i++) {
        const px = sx(data.times[i]);
        const py = sy(Math.max(yMin - 0.5, Math.min(yMax + 0.5, ys[i])));
        if (i === 0) c.moveTo(px, py); else c.lineTo(px, py);
      }
      c.stroke();
      c.restore();
    }
    c.restore();

    // Legend row along the top.
    let lx = pad.l;
    c.font = "600 11px system-ui, sans-serif";
    for (const s of SERIES) {
      if (!showExplicit.checked && (s.key === "euler" || s.key === "rk4")) continue;
      c.fillStyle = s.key === "exact" ? colors.ink : s.color;
      c.fillRect(lx, 10, 12, 3);
      c.fillStyle = colors.ink;
      c.fillText(s.label, lx + 16, 15);
      lx += c.measureText(s.label).width + 30;
    }

    c.fillStyle = colors.muted ?? colors.ink;
    c.font = "11px system-ui, sans-serif";
    c.fillText("1.5", 14, sy(1.5) + 4);
    c.fillText("0.0", 14, sy(0) + 4);
    c.fillText("-1.0", 10, sy(-1) + 4);
    c.fillText(`t = ${tMax.toFixed(1)} s`, w - pad.r - 58, ht - 8);
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
