// Hierarchical multigrid spatial-hash broadphase vs BVH and brute force.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["mixed-sizes", "Mixed sizes"],
  ["uniform", "Uniform"],
  ["clusters", "Clusters"],
];
const LVL_COLORS = ["#0d9488", "#2563eb", "#ea580c"];

export function mount(root, { MultigridLab }) {
  const lab = new MultigridLab("mixed-sizes");
  let running = true;

  choice(root, "Box distribution", PRESETS, "mixed-sizes", (p) => {
    lab.setPreset(p);
    draw();
  });
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Moving mixed-size boxes inside a hierarchical multigrid spatial hash highlighting exact overlapping pairs.",
    "square",
  );
  const say = caption(right);
  const stats = readouts(right, {
    pairs: "Overlapping pairs",
    mg: "Multigrid probes",
    bvh: "BVH node visits",
    brute: "Brute force checks",
    exact: "Matches brute force",
  });
  const bar = controls(right);
  const showGrid = bar.toggle("Show finest grid", true, () => draw());
  const pauseBtn = bar.button("Pause", () => {
    running = !running;
    pauseBtn.textContent = running ? "Pause" : "Resume";
  });

  const view = new View(canvas, { flat: true });
  let state = JSON.parse(lab.stateJson());

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();
    const s = Math.min(w, ht) - 18;
    const ox = (w - s) * 0.5;
    const oy = (ht - s) * 0.5;
    const px = (x) => ox + (x / 10) * s;
    const py = (y) => oy + (y / 10) * s;

    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.strokeRect(ox, oy, s, s);

    if (showGrid.checked) {
      c.strokeStyle = colors.line + "80";
      c.lineWidth = 0.7;
      c.beginPath();
      for (let g = state.base_cell; g < 10; g += state.base_cell) {
        c.moveTo(px(g), oy);
        c.lineTo(px(g), oy + s);
        c.moveTo(ox, py(g));
        c.lineTo(ox + s, py(g));
      }
      c.stroke();
    }

    const hitSet = new Set();
    state.pairs.forEach(([a, b]) => {
      hitSet.add(a);
      hitSet.add(b);
    });

    state.boxes.forEach((b, i) => {
      const col = LVL_COLORS[b.lvl] || "#64748b";
      const x = px(b.x - b.hx);
      const y = py(b.y - b.hy);
      const bw = (b.hx * 2 / 10) * s;
      const bh = (b.hy * 2 / 10) * s;
      c.fillStyle = hitSet.has(i) ? "#ef444455" : col + "33";
      c.fillRect(x, y, bw, bh);
      c.strokeStyle = hitSet.has(i) ? "#ef4444" : col;
      c.lineWidth = hitSet.has(i) ? 2.1 : 1.4;
      c.strokeRect(x, y, bw, bh);
    });
  }

  say("Teal = level 0 (fine), Blue = level 1 (mid), Orange = level 2 (coarse). Red boxes are colliding pairs verified equal to brute force.");
  return {
    redraw: draw,
    frame(dt) {
      if (running) {
        lab.step(Math.min(0.03, dt || 1 / 60));
        state = JSON.parse(lab.stateJson());
        stats.set({
          pairs: String(state.pairs.length),
          mg: String(state.mg_probes),
          bvh: String(state.bvh_visits),
          brute: String(state.brute_checks),
          exact: state.exact ? "Yes (100%)" : "No",
        });
      }
      draw();
    },
  };
}
