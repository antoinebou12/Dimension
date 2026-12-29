// Interactive bouncing balls over a paintable spatial restitution map e(x).

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["zones", "4 zones"],
  ["gradient", "Gradient"],
  ["checker", "Checker"],
  ["target", "Bouncy center"],
];

function eColor(e) {
  const t = Math.max(0, Math.min(1, e));
  const r = Math.round(239 - 200 * t);
  const g = Math.round(68 + 130 * t);
  const b = Math.round(68 + 165 * t);
  return `rgb(${r},${g},${b})`;
}

export function mount(root, { RestitutionSim }) {
  let sim = new RestitutionSim("zones");
  let brushMode = "paint";

  const pick = choice(root, "Restitution map preset", PRESETS, "zones", (v) => {
    sim.setPreset(v);
    draw();
  });
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Bouncing balls hitting a color-coded restitution floor map. Drag along the floor to paint restitution e, or click above to launch balls.",
    "wide",
  );
  canvas.style.cursor = "crosshair";
  const say = caption(right);
  const stats = readouts(right, {
    balls: "Active balls",
    maxE: "Highest energy left",
    theory: "e=0.78 peaks (h_n)",
  });
  const bar = controls(right);
  const brushE = bar.slider("Paint e value", { min: 5, max: 98, value: 92, format: (v) => (v / 100).toFixed(2) }, () => {});
  const modeSel = bar.select(
    "Pointer action",
    [["paint", "Paint floor map"], ["launch", "Launch ball"]],
    "paint",
    (v) => { brushMode = v; },
  );
  bar.button("Drop row", () => sim.dropRow());
  bar.button("Reset map", () => sim.setPreset(pick.value));

  const view = new View(canvas, { flat: true });
  let painting = false;
  let state = JSON.parse(sim.stateJson());

  function pointerToWorld(ev) {
    const rect = canvas.getBoundingClientRect();
    const u = Math.max(0, Math.min(1, (ev.clientX - rect.left) / rect.width));
    const v = Math.max(0, Math.min(1, 1 - (ev.clientY - rect.top) / rect.height));
    return [u, v];
  }

  canvas.addEventListener("pointerdown", (ev) => {
    const [u, v] = pointerToWorld(ev);
    if (brushMode === "paint" || v < 0.22) {
      painting = true;
      sim.paint(u, brushE.value / 100);
      canvas.setPointerCapture(ev.pointerId);
    } else {
      sim.launch(u * state.width, v * state.height, (u < 0.5 ? 1 : -1) * 1.1, 0.5);
    }
  });
  canvas.addEventListener("pointermove", (ev) => {
    if (!painting) return;
    const [u] = pointerToWorld(ev);
    sim.paint(u, brushE.value / 100);
  });
  canvas.addEventListener("pointerup", () => { painting = false; });

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const floorH = 26;
    const arenaH = ht - floorH - 12;
    const px = (x) => (x / state.width) * w;
    const py = (y) => ht - floorH - (y / state.height) * arenaH;

    // Analytic dashed lines h_n = h_0 * e^(2n) for e = 0.78.
    c.save();
    c.setLineDash([4, 5]);
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    state.theory.slice(0, 4).forEach((hp) => {
      const y = py(hp + 0.22);
      c.beginPath();
      c.moveTo(0, y);
      c.lineTo(w, y);
      c.stroke();
    });
    c.restore();

    // Floor restitution map cells.
    const map = state.map;
    const cellW = w / map.length;
    map.forEach((e, i) => {
      c.fillStyle = eColor(e);
      c.fillRect(i * cellW, ht - floorH, cellW + 0.8, floorH);
    });
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.4;
    c.beginPath();
    c.moveTo(0, ht - floorH);
    c.lineTo(w, ht - floorH);
    c.stroke();

    // Balls + trails.
    state.balls.forEach((b) => {
      c.beginPath();
      b.trail.forEach(([tx, ty], i) => (i === 0 ? c.moveTo(px(tx), py(ty)) : c.lineTo(px(tx), py(ty))));
      c.strokeStyle = eColor(b.e);
      c.globalAlpha = 0.4;
      c.lineWidth = 2;
      c.stroke();
      c.globalAlpha = 1;

      const x = px(b.x);
      const y = py(b.y);
      const r = (b.r / state.width) * w;
      c.beginPath();
      c.arc(x, y, Math.max(7, r), 0, Math.PI * 2);
      c.fillStyle = eColor(b.e);
      c.fill();
      c.strokeStyle = colors.stage;
      c.lineWidth = 2;
      c.stroke();

      c.fillStyle = colors.ink;
      c.font = "600 10px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillText(`${Math.round(b.energy * 100)}%`, x, y - Math.max(10, r + 4));
    });
    c.textAlign = "left";

    c.fillStyle = "#fff";
    c.font = w < 460 ? "600 10px system-ui, sans-serif" : "600 10.5px system-ui, sans-serif";
    c.fillText(
      w < 460
        ? "e(x): red = 0.10, cyan = 0.95"
        : "Restitution map e(x): red = dead clay (0.10), cyan = bouncy rubber (0.95)",
      10,
      ht - 9,
    );
  }

  say("Drag across the colored floor strip to paint restitution e, or switch to Launch ball and click anywhere above the floor.");
  modeSel.value = "paint";
  return {
    redraw: draw,
    frame(dt) {
      sim.step(Math.min(0.02, dt || 1 / 60));
      state = JSON.parse(sim.stateJson());
      const maxE = state.balls.reduce((m, b) => Math.max(m, b.energy), 0);
      stats.set({
        balls: String(state.balls.length),
        maxE: `${Math.round(maxE * 100)}%`,
        theory: state.theory.slice(0, 3).map((v) => v.toFixed(2)).join(" / ") + " m",
      });
      draw();
    },
  };
}
