// Interactive 1D cross-section diagram explaining Parallax Occlusion Mapping raymarching.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["cobblestone", "Cobblestone"],
  ["weathered-brick", "Brick"],
  ["cracked-rock", "Cracked rock"],
];

export function mount(root, { SurfaceMapSet }) {
  const presetPick = choice(root, "Profile", PRESETS, "cobblestone", () => rebuild());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Cross-section showing height field, horizontal POM layers, ray steps, interpolated hit and simple parallax comparison.", "tall");
  const say = caption(right);
  const stats = readouts(right, {
    steps: "Ray steps",
    uhit: "POM u hit",
    usimple: "Simple u hit",
    err: "Height error",
  });
  const bar = controls(right);
  const uStart = bar.slider("Entry u", { min: 15, max: 85, value: 62, format: (v) => (v / 100).toFixed(2) }, () => draw());
  const angle = bar.slider("View angle", { min: -60, max: 60, value: 44, format: (v) => `${v} deg` }, () => draw());
  const depth = bar.slider("Relief depth", { min: 4, max: 22, value: 14, format: (v) => (v / 100).toFixed(2) }, () => draw());
  const layers = bar.slider("POM layers", { min: 3, max: 20, value: 8 }, () => draw());

  const view = new View(canvas, { flat: true });
  let mapSet = null;

  function rebuild() {
    mapSet?.free();
    mapSet = new SurfaceMapSet(presetPick.value, 96, 10.0);
    draw();
  }

  function draw() {
    if (!mapSet) return;
    view.dirty = false;
    const tr = JSON.parse(mapSet.traceScanlineJson(0.45, Number(uStart.value) / 100, Number(angle.value), Number(depth.value) / 100, Number(layers.value)));
    stats.set({
      steps: String(tr.steps.length - 1),
      uhit: digits(tr.u_hit, 3),
      usimple: digits(tr.u_simple, 3),
      err: digits(tr.err, 4),
    });
    say("Orange line = view ray entering at top surface. Blue dots = layer samples. Green ring = interpolated POM intersection. Purple diamond = simple parallax guess.");

    const c = view.context;
    const w = view.width, ht = view.height;
    const pal = colors;
    view.clear();

    const pad = { l: 34, r: 16, t: 32, b: 26 };
    const pw = w - pad.l - pad.r;
    const ph = ht - pad.t - pad.b;
    const sx = (u) => pad.l + u * pw;
    const sy = (hVal) => pad.t + (1 - hVal) * ph;

    // Horizontal POM depth slices.
    const nLayers = Number(layers.value);
    c.strokeStyle = pal.line;
    c.lineWidth = 0.8;
    c.setLineDash([3, 3]);
    c.beginPath();
    for (let i = 0; i <= nLayers; i++) {
      const y = sy(1 - i / nLayers);
      c.moveTo(pad.l, y);
      c.lineTo(w - pad.r, y);
    }
    c.stroke();
    c.setLineDash([]);

    // Top geometric flat quad plane (h = 1).
    c.strokeStyle = "#64748b";
    c.lineWidth = 1.6;
    c.beginPath();
    c.moveTo(pad.l, sy(1));
    c.lineTo(w - pad.r, sy(1));
    c.stroke();

    // Solid height-field profile.
    const prof = tr.profile;
    c.beginPath();
    c.moveTo(sx(0), sy(0));
    for (let i = 0; i < prof.length; i++) {
      c.lineTo(sx(i / (prof.length - 1)), sy(prof[i]));
    }
    c.lineTo(sx(1), sy(0));
    c.closePath();
    c.fillStyle = "rgba(37, 99, 235, 0.22)";
    c.fill();
    c.strokeStyle = "#2563eb";
    c.lineWidth = 2.2;
    c.stroke();

    // Simple parallax point (single jump).
    const uS = Math.max(0, Math.min(1, tr.u_simple));
    const idxS = Math.min(prof.length - 1, Math.max(0, Math.round(uS * (prof.length - 1))));
    const hS = prof[idxS];
    c.fillStyle = "#a855f7";
    c.beginPath();
    c.moveTo(sx(uS), sy(hS) - 6);
    c.lineTo(sx(uS) + 6, sy(hS));
    c.lineTo(sx(uS), sy(hS) + 6);
    c.lineTo(sx(uS) - 6, sy(hS));
    c.closePath();
    c.fill();

    // POM view ray segments and discrete sample points.
    if (tr.steps.length) {
      c.strokeStyle = "#f97316";
      c.lineWidth = 2.2;
      c.beginPath();
      for (let i = 0; i < tr.steps.length; i++) {
        const [u, rd] = tr.steps[i];
        const x = sx(u), y = sy(1 - rd);
        if (i === 0) c.moveTo(x, y); else c.lineTo(x, y);
      }
      c.stroke();

      for (const [u, rd, sd] of tr.steps) {
        const x = sx(u);
        c.fillStyle = rd >= sd ? "#ef4444" : "#2563eb";
        c.beginPath();
        c.arc(x, sy(1 - rd), 3.6, 0, Math.PI * 2);
        c.fill();
      }
    }

    // Interpolated POM hit ring.
    const hx = sx(tr.u_hit);
    const hy = sy(tr.h_hit);
    c.beginPath();
    c.arc(hx, hy, 6.5, 0, Math.PI * 2);
    c.fillStyle = "#10b981";
    c.fill();
    c.strokeStyle = "#ffffff";
    c.lineWidth = 2;
    c.stroke();

    // Labels.
    c.fillStyle = pal.ink;
    c.font = "600 10.5px system-ui, sans-serif";
    c.fillText("Flat quad top (h = 1.0)", pad.l + 4, pad.t - 10);
    c.fillText("h = 0", 4, sy(0) + 3);
    c.fillText("h = 1", 4, sy(1) + 4);
    c.fillText("u = 0", pad.l, ht - 7);
    c.fillText("u = 1", w - pad.r - 28, ht - 7);
  }

  rebuild();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
    },
  };
}
