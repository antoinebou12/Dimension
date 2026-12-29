// Interactive 2D cohesive-bond fracture simulator with notched plate, shatter drop, and click-to-strike.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const MODES = [
  ["impact", "Impact drop"],
  ["shear", "Sideways shear"],
  ["bend", "3-point bend"],
  ["pull", "Tensile pull"],
  ["notched", "Notched plate"],
  ["shatter", "Shatter drop"],
];

export function mount(root, { FractureSim }) {
  const modePick = choice(root, "Load mode", MODES, "impact", () => reset());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "2D fractured plate made of polygonal shards linked by cohesive bonds. Click to strike.", "wide");
  canvas.style.cursor = "crosshair";
  const say = caption(right);
  const stats = readouts(right, {
    broken: "Broken bonds",
    pct: "Damage",
    time: "Time",
  });
  const bar = controls(right);
  const ductility = bar.slider("Ductility (brittle -> metal)", { min: 0, max: 100, value: 15, format: (v) => `${v}%` }, () => {
    sim?.setDuctility(ductility.value / 100);
  });
  const strength = bar.slider("Bond strength", { min: 6, max: 35, value: 14, format: (v) => (v / 100).toFixed(2) }, () => {
    sim?.setStrength(strength.value / 100);
  });
  const runToggle = bar.toggle("Running", true);
  bar.button("Reset / re-run", () => reset());

  const view = new View(canvas, { flat: true });
  let sim = null;
  let ring = null;

  canvas.addEventListener("pointerdown", (e) => {
    if (!sim) return;
    const r = canvas.getBoundingClientRect();
    const w = view.width, ht = view.height;
    const scale = Math.min(w / 6.8, ht / 4.4);
    const px = ((e.clientX - r.left) / r.width) * w;
    const py = ((e.clientY - r.top) / r.height) * ht;
    const wx = (px - w * 0.5) / scale;
    const wy = (ht * 0.88 - py) / scale;
    sim.strike(wx, wy, 0.0, -7.5);
    ring = { x: wx, y: wy, life: 1.0 };
    draw();
  });

  function reset() {
    sim?.free();
    sim = new FractureSim(modePick.value, ductility.value / 100);
    sim.setStrength(strength.value / 100);
    ring = null;
    if (modePick.value === "shear") {
      say("Top layer pushes sideways over the pinned bottom. Watch shear stress accumulate and snap bonds.");
    } else if (modePick.value === "notched") {
      say("A pre-cut notch concentrates Mode-I tensile stress so the crack unzips cleanly upward.");
    } else if (modePick.value === "shatter") {
      say("An unpinned brittle block drops freely onto the rigid floor. Click anywhere to strike fragments.");
    } else {
      say("Red-glowing bonds are near their von Mises stress limit. Click anywhere on the plate to strike it.");
    }
    draw();
  }

  function draw() {
    if (!sim) return;
    view.dirty = false;
    const state = JSON.parse(sim.stateJson());
    const pct = state.total_bonds ? Math.round((state.broken / state.total_bonds) * 100) : 0;
    stats.set({ broken: `${state.broken} / ${state.total_bonds}`, pct: `${pct}%`, time: `${state.time.toFixed(2)} s` });

    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const scale = Math.min(w / 6.8, ht / 4.4);
    const sx = (x) => w * 0.5 + x * scale;
    const sy = (y) => ht * 0.88 - y * scale;

    // Floor line.
    c.strokeStyle = colors.line;
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(0, sy(0)); c.lineTo(w, sy(0));
    c.stroke();

    // Shards.
    for (const s of state.shards) {
      const ca = Math.cos(s.a), sa = Math.sin(s.a);
      c.beginPath();
      s.poly.forEach((p, i) => {
        const wx = s.x + p[0] * ca - p[1] * sa;
        const wy = s.y + p[0] * sa + p[1] * ca;
        if (i === 0) c.moveTo(sx(wx), sy(wy)); else c.lineTo(sx(wx), sy(wy));
      });
      c.closePath();
      if (s.p) {
        c.fillStyle = "rgba(71, 85, 105, 0.72)";
      } else {
        const heat = Math.min(1, s.pl * 1.4);
        c.fillStyle = `rgb(${Math.round(90 + 150 * heat)}, ${Math.round(145 - 65 * heat)}, ${Math.round(215 - 120 * heat)})`;
      }
      c.fill();
      c.strokeStyle = "rgba(15, 23, 42, 0.45)";
      c.lineWidth = 1;
      c.stroke();
    }

    // Intact bonds colored by stress ratio.
    for (const [a, b, intact, ratio] of state.bonds) {
      if (!intact) continue;
      const sa = state.shards[a], sb = state.shards[b];
      const hot = Math.min(1, ratio);
      c.strokeStyle = hot > 0.65 ? `rgba(239, 68, 68, ${0.4 + 0.6 * hot})` : "rgba(15, 23, 42, 0.25)";
      c.lineWidth = 1.2 + hot * 1.6;
      c.beginPath();
      c.moveTo(sx(sa.x), sy(sa.y));
      c.lineTo(sx(sb.x), sy(sb.y));
      c.stroke();
    }

    // Falling striker ball in impact mode.
    if (modePick.value === "impact") {
      const [bx, by, br] = state.striker;
      c.beginPath();
      c.arc(sx(bx), sy(by), br * scale, 0, Math.PI * 2);
      c.fillStyle = "#f97316";
      c.fill();
      c.strokeStyle = "#fff";
      c.lineWidth = 2;
      c.stroke();
    }

    // Brief click-to-strike shock ring.
    if (ring && ring.life > 0) {
      c.beginPath();
      c.arc(sx(ring.x), sy(ring.y), (1.15 - ring.life) * 0.9 * scale, 0, Math.PI * 2);
      c.strokeStyle = `rgba(249, 115, 22, ${ring.life})`;
      c.lineWidth = 2.4;
      c.stroke();
    }
  }

  reset();
  return {
    redraw: draw,
    frame(dt) {
      if (ring) ring.life = Math.max(0, ring.life - dt * 2.5);
      if (sim && runToggle.checked) {
        sim.step(Math.min(dt, 0.018));
        draw();
      }
    },
  };
}
