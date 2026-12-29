// Elastomeric suction cup using Boyle's law pressure differential and rim peel penalty.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

export function mount(root, { SuctionCupLab }) {
  const lab = new SuctionCupLab();
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Cross-section of a silicone suction cup sealed to a glass wall under angled pull force.",
    "square",
  );
  const say = caption(right);
  const stats = readouts(right, {
    status: "Seal state",
    dp: "Pressure diff",
    hold: "Normal hold max",
    cap: "Peel capacity",
    integrity: "Seal margin",
  });
  const bar = controls(right);
  const pull = bar.slider("Pull force", { min: 0, max: 450, step: 5, value: 90, format: (v) => `${v} N` }, () => sync());
  const angle = bar.slider("Peel angle", { min: 0, max: 85, step: 5, value: 15, format: (v) => `${v} deg` }, () => sync());
  const radius = bar.slider("Cup radius", { min: 2, max: 8, step: 0.5, value: 4, format: (v) => `${v.toFixed(1)} cm` }, () => sync());
  const vacuum = bar.slider("Vacuum seal", { min: 15, max: 95, step: 5, value: 78, format: (v) => `${v}%` }, () => sync());
  bar.button("Re-attach cup", () => {
    lab.reattach();
    sync();
  });

  const view = new View(canvas, { flat: true });
  let s = null;

  function sync() {
    lab.setParams(pull.value, angle.value, radius.value, vacuum.value / 100);
    s = JSON.parse(lab.stateJson());
    stats.set({
      status: s.attached ? "SEALED" : "POPPED OFF",
      dp: `${s.delta_p_kpa.toFixed(1)} kPa`,
      hold: `${s.hold_n.toFixed(1)} N`,
      cap: `${s.cap_n.toFixed(1)} N`,
      integrity: `${Math.round(s.integrity * 100)}%`,
    });
    say(
      s.attached
        ? "Pulling off-axis concentrates load on one lip edge and drops effective capacity sharply. Raise Peel angle or Pull force to trigger pop-off."
        : "Air broke past the elastomer rim! Lower the pull force or peel angle, then click Re-attach cup.",
    );
    draw();
  }

  function draw() {
    if (!s) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const cx = w * 0.5;
    const wallY = ht * 0.68;
    const rPx = Math.min(w * 0.34, s.radius_cm * 18);
    const gapY = s.attached ? 0 : 28;
    const domeH = rPx * (0.58 + 0.35 * s.stretch);

    // Glass wall.
    c.fillStyle = "#bae6fd55";
    c.fillRect(w * 0.1, wallY, w * 0.8, 22);
    c.strokeStyle = "#0284c7";
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(w * 0.1, wallY);
    c.lineTo(w * 0.9, wallY);
    c.stroke();

    // Low-pressure cavity shading.
    if (s.attached) {
      c.beginPath();
      c.moveTo(cx - rPx * 0.82, wallY);
      c.quadraticCurveTo(cx, wallY - domeH * 1.45, cx + rPx * 0.82, wallY);
      c.closePath();
      c.fillStyle = "#2563eb22";
      c.fill();
    }

    // Elastomer cup dome.
    c.beginPath();
    c.moveTo(cx - rPx, wallY - gapY);
    c.quadraticCurveTo(cx - rPx * 0.72, wallY - gapY - domeH * 0.25, cx - rPx * 0.55, wallY - gapY - domeH * 0.55);
    c.quadraticCurveTo(cx, wallY - gapY - domeH * 1.15, cx + rPx * 0.55, wallY - gapY - domeH * 0.55);
    c.quadraticCurveTo(cx + rPx * 0.72, wallY - gapY - domeH * 0.25, cx + rPx, wallY - gapY);
    c.lineTo(cx + rPx * 0.8, wallY - gapY);
    c.quadraticCurveTo(cx, wallY - gapY - domeH * 1.38, cx - rPx * 0.8, wallY - gapY);
    c.closePath();
    c.fillStyle = s.attached ? "#0d9488cc" : "#ef4444aa";
    c.fill();
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.8;
    c.stroke();

    // Pull force vector arrow.
    const rad = (s.angle_deg * Math.PI) / 180;
    const ax = cx;
    const ay = wallY - gapY - domeH * 0.86;
    const len = 36 + Math.min(85, pull.value * 0.22);
    const tx = ax + Math.sin(rad) * len;
    const ty = ay - Math.cos(rad) * len;
    c.strokeStyle = s.attached ? "#ea580c" : "#ef4444";
    c.lineWidth = 3;
    c.beginPath();
    c.moveTo(ax, ay);
    c.lineTo(tx, ty);
    c.stroke();
    c.beginPath();
    c.arc(tx, ty, 4.5, 0, Math.PI * 2);
    c.fillStyle = s.attached ? "#ea580c" : "#ef4444";
    c.fill();

    c.fillStyle = colors.ink;
    c.font = "600 12px system-ui, sans-serif";
    c.fillText(`${pull.value} N @ ${angle.value} deg`, Math.min(tx + 8, w - 120), Math.max(ty, 22));
    c.fillText(s.attached ? "Vacuum cavity" : "Seal broken", cx - 40, wallY + 42);
  }

  sync();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
