// 1D Reynolds hydrodynamic slider bearing and Stribeck friction curve demo.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

export function mount(root, { lubricationSolveJson }) {
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Top: tilted-pad slider bearing wedge and Reynolds pressure profile. Bottom: Stribeck friction curve marking boundary, mixed, and hydrodynamic regimes.",
    "wide",
  );
  canvas.style.minHeight = "280px";
  const say = caption(right);
  const stats = readouts(right, {
    regime: "Regime",
    lambda: "Film ratio (h/sigma)",
    peak: "Peak pressure",
    load: "Load capacity",
    mu: "Friction mu",
  });
  const bar = controls(right);
  const hIn = bar.slider("Inlet gap h_in", { min: 10, max: 90, step: 2, value: 44, format: (v) => `${v} um` }, () => update());
  const hOut = bar.slider("Outlet gap h_out", { min: 4, max: 50, step: 1, value: 15, format: (v) => `${v} um` }, () => update());
  const visc = bar.slider("Oil viscosity eta", { min: 5, max: 160, step: 5, value: 45, format: (v) => `${(v / 1000).toFixed(3)} Pa*s` }, () => update());
  const speed = bar.slider("Runner speed U", { min: 1, max: 100, step: 1, value: 30, format: (v) => `${(v / 10).toFixed(1)} m/s` }, () => update());
  const rough = bar.slider("Roughness sigma", { min: 5, max: 80, step: 5, value: 15, format: (v) => `${(v / 10).toFixed(1)} um` }, () => update());

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    data = JSON.parse(
      lubricationSolveJson(hIn.value, hOut.value, visc.value / 1000, speed.value / 10, rough.value / 10),
    );
    stats.set({
      regime: data.regime,
      lambda: data.lambda.toFixed(2),
      peak: `${data.peak_kpa.toFixed(1)} kPa`,
      load: `${data.load_n_m.toFixed(1)} N/m`,
      mu: data.mu.toFixed(4),
    });
    if (hIn.value <= hOut.value) {
      say("A diverging wedge pulls oil apart instead of squeezing it, so cavitation clamps the gauge pressure to zero.");
    } else if (data.regime === "Boundary") {
      say("Surface peaks poke through the thin oil film (Lambda < 1), causing high boundary friction and wear.");
    } else if (data.regime === "Mixed") {
      say("Fluid pressure shares the load with rough asperities (1 <= Lambda < 3), near the lowest point of the Stribeck curve.");
    } else {
      say("A full hydrodynamic oil wedge separates both surfaces (Lambda >= 3), dropping friction far below dry contact.");
    }
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const narrow = w < 460;
    const splitY = ht * 0.48;
    const padL = narrow ? 38 : 52, padR = narrow ? 12 : 24;
    const pw = w - padL - padR;

    // Top panel: slider bearing wedge + pressure hill.
    const topBase = splitY - 22;
    const maxH = 95;
    const maxP = Math.max(20, data.peak_kpa * 1.15);

    c.fillStyle = colors.ink;
    c.font = narrow ? "600 10.5px system-ui, sans-serif" : "600 11.5px system-ui, sans-serif";
    c.fillText(narrow ? "Reynolds wedge & p(x)" : "1D Reynolds slider bearing: wedge & fluid pressure p(x)", padL, 18);

    // Lower moving runner bar.
    c.fillStyle = "#475569";
    c.fillRect(padL, topBase, pw, 10);

    // Oil film polygon.
    c.beginPath();
    data.xs.forEach((u, i) => {
      const x = padL + u * pw;
      const y = topBase - (data.heights_um[i] / maxH) * 58;
      if (i === 0) c.moveTo(x, y);
      else c.lineTo(x, y);
    });
    c.lineTo(padL + pw, topBase);
    c.lineTo(padL, topBase);
    c.closePath();
    c.fillStyle = "#38bdf866";
    c.fill();
    c.strokeStyle = "#0284c7";
    c.lineWidth = 2;
    c.stroke();

    // Tilted upper pad.
    const yPad0 = topBase - (data.heights_um[0] / maxH) * 58;
    const yPad1 = topBase - (data.heights_um[data.heights_um.length - 1] / maxH) * 58;
    c.beginPath();
    c.moveTo(padL, yPad0);
    c.lineTo(padL + pw, yPad1);
    c.lineTo(padL + pw, yPad1 - 12);
    c.lineTo(padL, yPad0 - 12);
    c.closePath();
    c.fillStyle = "#94a3b8";
    c.fill();

    // Pressure curve overlay.
    c.beginPath();
    data.xs.forEach((u, i) => {
      const x = padL + u * pw;
      const y = topBase - (data.pressures_kpa[i] / maxP) * (splitY - 56);
      if (i === 0) c.moveTo(x, y);
      else c.lineTo(x, y);
    });
    c.strokeStyle = "#ea580c";
    c.lineWidth = 2.6;
    c.stroke();

    // Divider line.
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(padL, splitY);
    c.lineTo(w - padR, splitY);
    c.stroke();

    // Bottom panel: Stribeck curve.
    const stTop = splitY + 30;
    const stH = ht - stTop - 32;
    c.fillStyle = colors.ink;
    c.font = narrow ? "600 10.5px system-ui, sans-serif" : "600 11.5px system-ui, sans-serif";
    c.fillText(narrow ? "Stribeck curve (mu vs Hersey)" : "Stribeck curve: friction mu vs Hersey number (log scale)", padL, splitY + 18);

    const xH = (hVal) => {
      const lg = Math.max(-9, Math.min(-4, Math.log10(Math.max(hVal, 1e-9))));
      return padL + ((lg + 9) / 5) * pw;
    };
    const yMu = (mu) => stTop + (1 - Math.max(0, Math.min(0.22, mu)) / 0.22) * stH;

    // Regime background bands.
    c.fillStyle = "#ef444414";
    c.fillRect(padL, stTop, pw * 0.28, stH);
    c.fillStyle = "#f59e0b14";
    c.fillRect(padL + pw * 0.28, stTop, pw * 0.26, stH);
    c.fillStyle = "#0ea5e914";
    c.fillRect(padL + pw * 0.54, stTop, pw * 0.46, stH);

    c.strokeStyle = colors.line;
    c.strokeRect(padL, stTop, pw, stH);

    c.fillStyle = colors["ink-2"];
    c.font = "10.5px system-ui, sans-serif";
    c.fillText("Boundary", padL + 8, stTop + 14);
    c.fillText("Mixed", padL + pw * 0.34, stTop + 14);
    c.fillText("Hydrodynamic", padL + pw * 0.65, stTop + 14);

    // Stribeck line.
    c.beginPath();
    data.stribeck.forEach((pt, i) => {
      const x = xH(pt.h);
      const y = yMu(pt.mu);
      if (i === 0) c.moveTo(x, y);
      else c.lineTo(x, y);
    });
    c.strokeStyle = "#2563eb";
    c.lineWidth = 2.5;
    c.stroke();

    // Live operating marker matched to the bearing's film ratio Lambda so it always matches the active regime band.
    const pts = data.stribeck;
    let markerPt = pts[0];
    if (data.lambda >= pts[pts.length - 1].lam) {
      markerPt = pts[pts.length - 1];
    } else {
      for (let i = 0; i < pts.length - 1; i++) {
        if (data.lambda >= pts[i].lam && data.lambda <= pts[i + 1].lam) {
          const t = (data.lambda - pts[i].lam) / Math.max(1e-9, pts[i + 1].lam - pts[i].lam);
          markerPt = {
            h: 10 ** (Math.log10(pts[i].h) + t * (Math.log10(pts[i + 1].h) - Math.log10(pts[i].h))),
            mu: pts[i].mu + t * (pts[i + 1].mu - pts[i].mu),
          };
          break;
        }
      }
    }
    const mx = xH(markerPt.h);
    const my = yMu(markerPt.mu);
    c.beginPath();
    c.arc(mx, my, 6, 0, Math.PI * 2);
    c.fillStyle = "#ea580c";
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();

    c.fillStyle = colors["ink-2"];
    c.textAlign = "center";
    c.fillText("Hersey number (eta * U / p)", padL + pw * 0.5, ht - 8);
    c.textAlign = "right";
    c.fillText("0.22", padL - 6, stTop + 8);
    c.fillText("0.00", padL - 6, stTop + stH);
    c.textAlign = "left";
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
