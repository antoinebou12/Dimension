// Interactive Mohr's circle mixed-mode tensile + sideways shear crack-angle visualizer.

import { View, colors } from "../view.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";

export function mount(root, { fractureCriterionJson }) {
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Mohr's circle and oriented crack plane under tension and sideways shear.", "wide");
  const say = caption(right);
  const stats = readouts(right, {
    vm: "von Mises stress",
    angle: "Crack angle",
    s1: "Principal s1 / s2",
    status: "State",
  });
  const bar = controls(right);
  const sigma = bar.slider("Tension (sigma)", { min: -80, max: 120, value: 0, format: (v) => `${v} MPa` }, () => draw());
  const tau = bar.slider("Sideways shear (tau)", { min: 0, max: 90, value: 55, format: (v) => `${v} MPa` }, () => draw());
  const tough = bar.slider("Toughness limit", { min: 40, max: 140, value: 85, format: (v) => `${v} MPa` }, () => draw());
  bar.button("Pure tension", () => { sigma.value = "95"; tau.value = "0"; draw(); });
  bar.button("Pure sideways shear", () => { sigma.value = "0"; tau.value = "55"; draw(); });

  const view = new View(canvas, { flat: true });

  function draw() {
    view.dirty = false;
    const res = JSON.parse(fractureCriterionJson(sigma.value, tau.value, tough.value));
    stats.set({
      vm: `${digits(res.vm, 3)} MPa`,
      angle: `${digits(res.angle, 3)} deg`,
      s1: `${Math.round(res.s1)} / ${Math.round(res.s2)} MPa`,
      status: res.breaks ? "FRACTURES" : "Intact",
    });
    say(res.breaks
      ? `von Mises (${res.vm.toFixed(1)} MPa) exceeds toughness (${tough.value} MPa). Crack opens along ${res.angle.toFixed(1)} deg.`
      : "Below fracture limit. Increase tension or sideways shear until the circle crosses the failure threshold.");

    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();

    // Left half: Mohr's circle.
    const cx = w * 0.30, cy = ht * 0.52;
    const scale = Math.min(w * 0.22, ht * 0.36) / 140;
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(w * 0.04, cy); c.lineTo(w * 0.56, cy);
    c.moveTo(cx, ht * 0.08); c.lineTo(cx, ht * 0.92);
    c.stroke();

    const avg = 0.5 * sigma.value;
    c.beginPath();
    c.arc(cx + avg * scale, cy, Math.max(4, res.r * scale), 0, Math.PI * 2);
    c.strokeStyle = res.breaks ? "#ef4444" : "#2563eb";
    c.lineWidth = 2.4;
    c.stroke();

    // Stress point (sigma, tau).
    c.beginPath();
    c.arc(cx + sigma.value * scale, cy - tau.value * scale, 5.5, 0, Math.PI * 2);
    c.fillStyle = "#f97316";
    c.fill();

    // Right half: block with crack plane line.
    const bx = w * 0.77, by = ht * 0.52;
    const bs = Math.min(w, ht) * 0.26;
    c.fillStyle = res.breaks ? "rgba(239, 68, 68, 0.14)" : "rgba(37, 99, 235, 0.14)";
    c.strokeStyle = colors.ink;
    c.lineWidth = 2;
    c.fillRect(bx - bs, by - bs, bs * 2, bs * 2);
    c.strokeRect(bx - bs, by - bs, bs * 2, bs * 2);

    const rad = (res.angle * Math.PI) / 180;
    c.strokeStyle = res.breaks ? "#ef4444" : "#0d9488";
    c.lineWidth = 3;
    c.beginPath();
    c.moveTo(bx - Math.cos(rad) * bs * 1.12, by + Math.sin(rad) * bs * 1.12);
    c.lineTo(bx + Math.cos(rad) * bs * 1.12, by - Math.sin(rad) * bs * 1.12);
    c.stroke();

    c.fillStyle = colors.ink;
    c.font = "600 11px system-ui, sans-serif";
    c.fillText("Mohr's circle (sigma vs tau)", w * 0.08, 18);
    c.fillText(`Crack plane (${res.angle.toFixed(0)} deg)`, bx - bs * 0.85, 18);
  }

  draw();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
