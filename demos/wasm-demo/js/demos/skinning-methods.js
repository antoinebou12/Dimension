// 4-way comparison of LBS, DQS, Spherical Blend Skinning (SBS), and Bulge-Free DQS.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const PANELS = [
  { key: "linear", title: "Linear (LBS)", color: "#ef4444" },
  { key: "dual", title: "Dual Quat (DQS)", color: "#f97316" },
  { key: "sbs", title: "Spherical Blend (SBS)", color: "#0d9488" },
  { key: "bulge_free", title: "Bulge-Free DQS", color: "#2563eb" },
];

export function mount(root, { skinningCompareJson }) {
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Four side-by-side panels showing arm bend silhouettes and joint twist cross-sections for LBS, DQS, SBS, and Bulge-Free DQS.", "wide");
  const say = caption(right);
  const stats = readouts(right, {
    lbs: "LBS twist kept",
    dqs: "DQS bulge",
    sbs: "SBS twist kept",
    bf: "Bulge-Free bulge",
  });
  const bar = controls(right);
  const elbow = bar.slider("Elbow bend", { min: 0, max: 130, value: 95, format: (v) => `${v} deg` }, () => update());
  const twist = bar.slider("Forearm twist", { min: 0, max: 180, value: 120, format: (v) => `${v} deg` }, () => update());

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    data = JSON.parse(skinningCompareJson(elbow.value, twist.value));
    const m = data.methods;
    stats.set({
      lbs: `${m.linear.twist_pct.toFixed(0)}%`,
      dqs: `${m.dual.bulge_pct >= 0 ? "+" : ""}${m.dual.bulge_pct.toFixed(1)}%`,
      sbs: `${m.sbs.twist_pct.toFixed(0)}%`,
      bf: `${m.bulge_free.bulge_pct >= 0 ? "+" : ""}${m.bulge_free.bulge_pct.toFixed(1)}%`,
    });
    say("Top of each panel shows the arm side silhouette (outer elbow bulge); bottom circle shows the joint cross-section (twist collapse).");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const pw = w / 4;

    PANELS.forEach((p, idx) => {
      const m = data.methods[p.key];
      const x0 = idx * pw;
      c.save();
      c.beginPath();
      c.rect(x0, 0, pw, ht);
      c.clip();

      if (idx > 0) {
        c.strokeStyle = colors.line;
        c.lineWidth = 1;
        c.beginPath();
        c.moveTo(x0, 0); c.lineTo(x0, ht);
        c.stroke();
      }

      // Title.
      c.fillStyle = colors.ink;
      c.font = "600 11px system-ui, sans-serif";
      c.fillText(p.title, x0 + 8, 18);

      // Arm bend silhouette (top region).
      const scale = Math.min(pw / 2.2, (ht * 0.56) / 1.4);
      const ax = (x) => x0 + pw * 0.52 + x * scale;
      const ay = (y) => ht * 0.36 - y * scale;
      c.beginPath();
      m.top.forEach(([x, y], i) => (i === 0 ? c.moveTo(ax(x), ay(y)) : c.lineTo(ax(x), ay(y))));
      for (let i = m.bot.length - 1; i >= 0; i--) {
        const [x, y] = m.bot[i];
        c.lineTo(ax(x), ay(y));
      }
      c.closePath();
      c.fillStyle = p.color + "35";
      c.fill();
      c.strokeStyle = p.color;
      c.lineWidth = 2;
      c.stroke();

      // Rest-radius circle + deformed twist cross-section (bottom region).
      const cx = x0 + pw * 0.5;
      const cy = ht * 0.77;
      const rScale = Math.min(pw * 0.25, ht * 0.14) / 0.22;
      c.save();
      c.setLineDash([3, 3]);
      c.strokeStyle = colors.line;
      c.lineWidth = 1.2;
      c.beginPath();
      c.arc(cx, cy, 0.22 * rScale, 0, Math.PI * 2);
      c.stroke();
      c.restore();

      c.beginPath();
      m.ring.forEach(([y, z], i) => {
        const px = cx + y * rScale;
        const py = cy - z * rScale;
        if (i === 0) c.moveTo(px, py); else c.lineTo(px, py);
      });
      c.closePath();
      c.fillStyle = p.color + "33";
      c.fill();
      c.strokeStyle = p.color;
      c.lineWidth = 1.8;
      c.stroke();

      c.fillStyle = colors.ink;
      c.font = "11px system-ui, sans-serif";
      c.fillText(`twist ${m.twist_pct.toFixed(0)}%`, x0 + 8, ht - 10);
      c.restore();
    });
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
