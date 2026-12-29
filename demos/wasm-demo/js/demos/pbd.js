// Side-by-side PBD vs XPBD hanging chain comparison.

import { View, colors } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

export function mount(root, { PbdLab }) {
  const lab = new PbdLab(10);
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Side-by-side hanging chains comparing iteration-dependent PBD against compliant XPBD.",
    "wide",
  );
  legend(left, [
    ["bad", "Classic PBD (changes with iterations)"],
    ["s1", "XPBD (compliance alpha / dt^2)"],
  ]);

  const say = caption(right);
  const stats = readouts(right, {
    pbdStretch: "PBD stretch",
    xpbdStretch: "XPBD stretch",
    pbdSag: "PBD tip sag",
    xpbdSag: "XPBD tip sag",
  });
  const bar = controls(right);
  const iters = bar.slider("Iterations", { min: 1, max: 24, value: 4 }, () => sync());
  const stiff = bar.slider("PBD stiffness k", { min: 10, max: 100, step: 5, value: 30, format: (v) => (v / 100).toFixed(2) }, () => sync());
  const comp = bar.slider("XPBD compliance", { min: 2, max: 120, step: 2, value: 18, format: (v) => (v / 100000).toFixed(5) }, () => sync());
  bar.button("Poke tips", () => lab.poke());
  bar.button("Reset", () => lab.reset());

  const view = new View(canvas, { flat: true });
  let state = JSON.parse(lab.stateJson());

  function sync() {
    lab.setParams(iters.value, 1 / 60, stiff.value / 100, comp.value / 100000);
    say("Raise Iterations from 2 to 20: classic PBD suddenly stiffens and jumps up, while XPBD preserves nearly identical sag thanks to alpha / dt^2.");
  }

  function drawChain(c, pts, ox, oy, scale, color, title) {
    c.fillStyle = color;
    c.font = "600 12px system-ui, sans-serif";
    c.textAlign = "center";
    c.fillText(title, ox, 26);

    c.beginPath();
    pts.forEach(([x, y], i) => {
      const sx = ox + x * scale * 0.55;
      const sy = oy - y * scale;
      if (i === 0) c.moveTo(sx, sy);
      else c.lineTo(sx, sy);
    });
    c.strokeStyle = color;
    c.lineWidth = 4;
    c.lineCap = "round";
    c.lineJoin = "round";
    c.stroke();

    pts.forEach(([x, y], i) => {
      const sx = ox + x * scale * 0.55;
      const sy = oy - y * scale;
      c.beginPath();
      c.arc(sx, sy, i === 0 ? 6.5 : 4.2, 0, Math.PI * 2);
      c.fillStyle = i === 0 ? colors.ink : color;
      c.fill();
      c.strokeStyle = colors.stage;
      c.lineWidth = 1.5;
      c.stroke();
    });
    c.textAlign = "left";
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const oy = 52;
    const scale = Math.min(w * 0.24, (ht - oy - 24) / 3.1);

    // Divider.
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(w * 0.5, 16);
    c.lineTo(w * 0.5, ht - 16);
    c.stroke();

    drawChain(c, state.pbd, w * 0.24, oy, scale, "#ef4444", "Classic PBD");
    drawChain(c, state.xpbd, w * 0.72, oy, scale, "#2563eb", "XPBD (compliant)");
  }

  sync();
  return {
    redraw: draw,
    frame() {
      lab.step();
      state = JSON.parse(lab.stateJson());
      stats.set({
        pbdStretch: `${state.pbd_stretch.toFixed(1)}%`,
        xpbdStretch: `${state.xpbd_stretch.toFixed(1)}%`,
        pbdSag: `${state.pbd_sag.toFixed(2)} m`,
        xpbdSag: `${state.xpbd_sag.toFixed(2)} m`,
      });
      draw();
    },
  };
}
