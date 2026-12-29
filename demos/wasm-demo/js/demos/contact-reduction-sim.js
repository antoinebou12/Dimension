// Live side-by-side physics comparison: dense raw contacts vs 4-point reduced manifold.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["crate", "Crate drop"],
  ["ramp", "Ramp slide"],
  ["stack", "Box stack"],
];

export function mount(root, { ManifoldSim }) {
  const pick = choice(root, "Scenario", PRESETS, "crate", () => reset());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Split viewport comparing raw 18-contact simulation on the left with 4-point reduced simulation on the right.", "wide");
  const say = caption(right);
  const stats = readouts(right, {
    raw: "Raw solver rows",
    reduced: "Reduced rows",
    tilt: "Tilt difference",
    saved: "Work saved",
  });
  const bar = controls(right);
  const running = bar.toggle("Running", true);
  bar.button("Nudge both", () => sim?.nudge(2.0, 2.2));
  bar.button("Reset", () => reset());

  const view = new View(canvas, { flat: true });
  let sim = null;

  function reset() {
    sim?.free();
    sim = new ManifoldSim(pick.value);
    say("Left solves every raw contact row; right keeps only the 4 widest support points (orange = deepest P0).");
    draw();
  }

  function drawHalf(c, x0, halfW, ht, slope, body, top, title, accent, showAllActive) {
    const scale = Math.min(halfW / 4.2, ht / 3.4);
    const sx = (x) => x0 + halfW * 0.5 + x * scale;
    const sy = (y) => ht * 0.78 - y * scale;

    c.save();
    c.beginPath();
    c.rect(x0, 0, halfW, ht);
    c.clip();

    // Supporting floor or ramp.
    const tanS = Math.tan(slope);
    c.strokeStyle = colors.line;
    c.lineWidth = 2.4;
    c.beginPath();
    c.moveTo(sx(-2.4), sy(-2.4 * tanS));
    c.lineTo(sx(2.4), sy(2.4 * tanS));
    c.stroke();

    const drawBox = (b, fill) => {
      c.save();
      c.translate(sx(b.x), sy(b.y));
      c.rotate(-b.a);
      c.fillStyle = fill;
      c.strokeStyle = accent;
      c.lineWidth = 2;
      c.fillRect(-b.hx * scale, -b.hy * scale, b.hx * 2 * scale, b.hy * 2 * scale);
      c.strokeRect(-b.hx * scale, -b.hy * scale, b.hx * 2 * scale, b.hy * 2 * scale);
      c.restore();

      // Raw candidate points (muted gray).
      for (const [cx, cy] of b.raw) {
        c.beginPath();
        c.arc(sx(cx), sy(cy), 2.5, 0, Math.PI * 2);
        c.fillStyle = "rgba(100, 116, 139, 0.55)";
        c.fill();
      }
      // Active solver points.
      b.active.forEach(([cx, cy], idx) => {
        c.beginPath();
        c.arc(sx(cx), sy(cy), showAllActive ? 4.2 : 5.5, 0, Math.PI * 2);
        c.fillStyle = !showAllActive && idx === 0 ? "#f97316" : accent;
        c.fill();
        c.strokeStyle = "#fff";
        c.lineWidth = 1.2;
        c.stroke();
      });
    };

    drawBox(body, accent + "33");
    if (top) drawBox(top, accent + "22");

    c.fillStyle = colors.ink;
    c.font = "600 12px system-ui, sans-serif";
    c.fillText(`${title} (${body.rows} rows)`, x0 + 12, 22);
    c.restore();
  }

  function draw() {
    if (!sim) return;
    view.dirty = false;
    const state = JSON.parse(sim.stateJson());
    const saved = state.raw.rows > 0
      ? Math.max(0, Math.round((1 - state.reduced.rows / state.raw.rows) * 100))
      : 0;
    const tiltDiff = Math.abs(state.raw.tilt - state.reduced.tilt);
    stats.set({
      raw: String(state.raw.rows),
      reduced: String(state.reduced.rows),
      tilt: `${tiltDiff.toFixed(1)} deg`,
      saved: `${saved}%`,
    });

    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    drawHalf(c, 0, w * 0.5, ht, state.slope, state.raw, state.raw_top, "Raw manifold", "#64748b", true);
    drawHalf(c, w * 0.5, w * 0.5, ht, state.slope, state.reduced, state.reduced_top, "4-pt reduced", "#2563eb", false);

    c.strokeStyle = colors.line;
    c.lineWidth = 1.5;
    c.beginPath();
    c.moveTo(w * 0.5, 0);
    c.lineTo(w * 0.5, ht);
    c.stroke();
  }

  reset();
  return {
    redraw: draw,
    frame(dt) {
      if (sim && running.checked) {
        sim.step(Math.min(dt, 0.02));
        draw();
      }
    },
  };
}
