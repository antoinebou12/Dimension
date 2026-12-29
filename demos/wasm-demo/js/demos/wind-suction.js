// Coupled turbulent wind tunnel: XPBD flag ribbon + Foam, Wood, and Steel rigid blocks.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const BLOCK_COLORS = {
  Foam: "#38bdf8",
  Wood: "#d97706",
  Steel: "#475569",
};

export function mount(root, { WindLab }) {
  const lab = new WindLab();
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Turbulent wind field blowing arrows across a waving flag ribbon and three rigid blocks of different masses.",
    "wide",
  );
  const say = caption(right);
  const stats = readouts(right, {
    wind: "Mean wind U_0",
    gust: "Gust amplitude",
    reach: "Flag reach",
  });
  const bar = controls(right);
  const speed = bar.slider("Wind speed", { min: 0, max: 18, step: 0.5, value: 7.5, format: (v) => `${v.toFixed(1)} m/s` }, () => sync());
  const gust = bar.slider("Gustiness", { min: 0, max: 8, step: 0.5, value: 2.5, format: (v) => `${v.toFixed(1)} m/s` }, () => sync());
  bar.button("Reset tunnel", () => lab.reset());

  const view = new View(canvas, { flat: true });
  let state = JSON.parse(lab.stateJson());

  function sync() {
    lab.setWind(speed.value, gust.value);
    say("Quadratic aerodynamic drag F = 0.5 * rho * C_d * A * |v_rel| * v_rel billows the flag and pushes Foam past Coulomb friction before Steel budges.");
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const px = (x) => ((x + 3.8) / 7.6) * w;
    const py = (y) => ht - 26 - (y / 3.6) * (ht - 46);

    // Wind vector arrows.
    c.strokeStyle = "#38bdf877";
    c.lineWidth = 1.6;
    state.arrows.forEach(([ax, ay, vx, vy]) => {
      const x0 = px(ax);
      const y0 = py(ay);
      const x1 = x0 + vx * 2.4;
      const y1 = y0 - vy * 2.4;
      c.beginPath();
      c.moveTo(x0, y0);
      c.lineTo(x1, y1);
      c.stroke();
      c.beginPath();
      c.arc(x1, y1, 2.2, 0, Math.PI * 2);
      c.fillStyle = "#0284c788";
      c.fill();
    });

    // Ground line.
    c.fillStyle = colors.line;
    c.fillRect(0, py(0), w, ht - py(0));

    // Flagpole + waving XPBD cloth ribbon.
    const poleX = px(state.flag[0][0]);
    c.strokeStyle = colors.ink;
    c.lineWidth = 4;
    c.beginPath();
    c.moveTo(poleX, py(0));
    c.lineTo(poleX, py(3.15));
    c.stroke();

    c.beginPath();
    state.flag.forEach(([fx, fy], i) => (i === 0 ? c.moveTo(px(fx), py(fy)) : c.lineTo(px(fx), py(fy))));
    for (let i = state.flag.length - 1; i >= 0; i--) {
      c.lineTo(px(state.flag[i][0]), py(state.flag[i][1] - 0.52));
    }
    c.closePath();
    c.fillStyle = "#e11d48cc";
    c.fill();
    c.strokeStyle = "#9f1239";
    c.lineWidth = 1.6;
    c.stroke();

    // Rigid blocks.
    state.blocks.forEach((b) => {
      const x = px(b.x - b.hx);
      const y = py(b.y + b.hy);
      const bw = px(b.x + b.hx) - x;
      const bh = py(b.y - b.hy) - y;
      c.fillStyle = BLOCK_COLORS[b.label] || "#64748b";
      c.fillRect(x, y, bw, bh);
      c.strokeStyle = colors.ink;
      c.lineWidth = 1.4;
      c.strokeRect(x, y, bw, bh);
      c.fillStyle = "#fff";
      c.font = bw < 36 ? "600 8.5px system-ui, sans-serif" : "600 10.5px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillText(bw < 28 ? b.label[0] : b.label, x + bw * 0.5, y + bh * 0.55);
    });
    c.textAlign = "left";
  }

  sync();
  return {
    redraw: draw,
    frame(dt) {
      lab.step(Math.min(0.02, dt || 1 / 60));
      state = JSON.parse(lab.stateJson());
      stats.set({
        wind: `${state.wind.toFixed(1)} m/s`,
        gust: `${state.gust.toFixed(1)} m/s`,
        reach: `${state.reach.toFixed(2)} m`,
      });
      draw();
    },
  };
}
