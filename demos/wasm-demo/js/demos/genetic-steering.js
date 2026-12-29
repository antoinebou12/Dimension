// Genetic algorithm evolving 48 steering agents around two obstacles to a clickable target.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

export function mount(root, { SteeringGaLab }) {
  const lab = new SteeringGaLab(19);
  let running = true;
  let accum = 0;

  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Genetic algorithm steering arena where agent trajectories evolve around two circular obstacles toward the green target. Click anywhere to move the target.",
    "wide",
  );
  canvas.style.cursor = "crosshair";
  const say = caption(right);
  const stats = readouts(right, {
    gen: "Generation",
    reached: "Reached target",
    best: "Best fitness",
    mean: "Mean fitness",
  });
  const bar = controls(right);
  const mut = bar.slider(
    "Mutation rate",
    { min: 2, max: 40, step: 2, value: 14, format: (v) => `${v}%` },
    () => lab.setMutation(mut.value / 100),
  );
  const runBtn = bar.button("Pause", () => {
    running = !running;
    runBtn.textContent = running ? "Pause" : "Resume";
  });
  bar.button("Reset population", () => {
    lab.reset(Math.floor(Math.random() * 1000) + 1);
    update();
  });

  const view = new View(canvas, { flat: true });
  let state = JSON.parse(lab.stateJson());

  canvas.addEventListener("pointerdown", (ev) => {
    const rect = canvas.getBoundingClientRect();
    const u = Math.max(0.18, Math.min(0.94, (ev.clientX - rect.left) / rect.width));
    const v = Math.max(0.12, Math.min(0.88, (ev.clientY - rect.top) / rect.height));
    lab.setTarget(u, v);
    update();
  });

  function update() {
    state = JSON.parse(lab.stateJson());
    stats.set({
      gen: String(state.gen),
      reached: `${state.reached} / 48`,
      best: state.best.toFixed(1),
      mean: state.mean.toFixed(1),
    });
    draw();
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();
    const px = (x) => x * w;
    const py = (y) => y * ht;

    // Obstacles.
    state.obs.forEach(([ox, oy, r]) => {
      c.beginPath();
      c.arc(px(ox), py(oy), r * Math.min(w, ht), 0, Math.PI * 2);
      c.fillStyle = "#64748b44";
      c.fill();
      c.strokeStyle = "#475569";
      c.lineWidth = 2;
      c.stroke();
    });

    // Candidate agent paths (best drawn last on top).
    for (let i = state.paths.length - 1; i >= 0; i--) {
      const a = state.paths[i];
      c.beginPath();
      a.pts.forEach(([x, y], j) => (j === 0 ? c.moveTo(px(x), py(y)) : c.lineTo(px(x), py(y))));
      if (i === 0) {
        c.strokeStyle = "#2563eb";
        c.lineWidth = 3;
      } else if (a.ok) {
        c.strokeStyle = "#0d948888";
        c.lineWidth = 1.6;
      } else {
        c.strokeStyle = a.crash ? "#ef444444" : colors.muted + "55";
        c.lineWidth = 1.1;
      }
      c.stroke();
    }

    // Start & target circles.
    c.beginPath();
    c.arc(px(state.start[0]), py(state.start[1]), 8, 0, Math.PI * 2);
    c.fillStyle = "#ea580c";
    c.fill();
    c.beginPath();
    c.arc(px(state.target[0]), py(state.target[1]), 14, 0, Math.PI * 2);
    c.fillStyle = "#16a34a44";
    c.fill();
    c.strokeStyle = "#16a34a";
    c.lineWidth = 2.5;
    c.stroke();

    c.fillStyle = colors.ink;
    c.font = "600 10.5px system-ui, sans-serif";
    c.fillText("Start", px(state.start[0]) - 14, py(state.start[1]) - 13);
    c.fillText("Target", px(state.target[0]) - 18, py(state.target[1]) - 18);
  }

  say("Click anywhere inside the arena to relocate the green target and watch the evolving steering genomes adapt.");
  update();
  return {
    redraw: draw,
    frame(dt) {
      if (running) {
        accum += dt || 1 / 60;
        if (accum > 0.08 && state.gen < 160) {
          accum = 0;
          lab.stepGenerations(1);
          update();
        }
      } else if (view.dirty) {
        draw();
      }
    },
  };
}
