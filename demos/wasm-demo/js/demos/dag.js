// Directed Acyclic Graph (DAG): Kahn topological order, cycle detection, and Critical Path Method.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const PRESETS = [
  ["physics-frame", "Physics frame"],
  ["build-pipeline", "Build pipeline"],
  ["diamond-race", "Diamond race"],
];

export function mount(root, { dagAnalyzeJson }) {
  const pick = choice(root, "Task graph preset", PRESETS, "physics-frame", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Layered directed acyclic graph highlighting the zero-slack critical path in red or detected cycle nodes.",
    "wide",
  );
  const say = caption(right);
  const stats = readouts(right, {
    status: "Graph status",
    makespan: "Total makespan",
    order: "Topo order",
  });
  const bar = controls(right);
  const cycleToggle = bar.toggle("Inject cycle edge", false, () => update());

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    data = JSON.parse(dagAnalyzeJson(pick.value, cycleToggle.checked));
    stats.set({
      status: data.has_cycle ? "CYCLE DETECTED" : "Valid DAG",
      makespan: data.has_cycle ? "blocked" : `${data.makespan.toFixed(1)} ms`,
      order: data.has_cycle
        ? "none"
        : data.order.map((idx) => data.nodes[idx].name).join(" > "),
    });
    say(
      data.has_cycle
        ? "Kahn's queue ran dry before visiting every node, proving a dependency cycle exists."
        : "Red nodes have zero slack: delaying any of them pushes back the total makespan. Blue nodes can slip without hurting completion.",
    );
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const maxLayer = data.nodes.reduce((m, n) => Math.max(m, n.layer), 1);
    const narrow = w < 460;
    const rw = Math.min(narrow ? 56 : 86, Math.floor((w - 28) / (maxLayer + 1)) - 8);
    const rh = narrow ? 36 : 44;
    const padX = rw * 0.5 + 14;
    const padY = 44;
    const pos = data.nodes.map((n) => [
      padX + (n.layer / maxLayer) * (w - padX * 2),
      padY + n.slot * (ht - padY * 2),
    ]);

    const cycleSet = new Set(data.cycle_nodes);

    // Directed edges with arrowheads.
    data.edges.forEach(([u, v], idx) => {
      const [x0, y0] = pos[u];
      const [x1, y1] = pos[v];
      const isCycleEdge = data.has_cycle && idx === data.edges.length - 1;
      const isCrit = !data.has_cycle && data.nodes[u].crit && data.nodes[v].crit;
      c.strokeStyle = isCycleEdge ? "#ef4444" : isCrit ? "#dc2626" : colors.muted;
      c.lineWidth = isCycleEdge || isCrit ? 2.6 : 1.5;
      if (isCycleEdge) c.setLineDash([6, 4]);
      else c.setLineDash([]);

      c.beginPath();
      if (isCycleEdge) {
        c.moveTo(x0, y0 + rh * 0.5);
        c.quadraticCurveTo((x0 + x1) * 0.5, ht - 12, x1, y1 + rh * 0.5);
      } else {
        c.moveTo(x0, y0);
        c.lineTo(x1, y1);
      }
      c.stroke();
      c.setLineDash([]);
    });

    // Nodes.
    data.nodes.forEach((n, i) => {
      const [cx, cy] = pos[i];
      const isCrit = n.crit && !data.has_cycle;
      const inCycle = cycleSet.has(i);
      c.fillStyle = inCycle ? "#fee2e2" : isCrit ? "#fef2f2" : "#eff6ff";
      c.strokeStyle = inCycle || isCrit ? "#dc2626" : "#2563eb";
      c.lineWidth = isCrit || inCycle ? 2.4 : 1.6;
      c.fillRect(cx - rw * 0.5, cy - rh * 0.5, rw, rh);
      c.strokeRect(cx - rw * 0.5, cy - rh * 0.5, rw, rh);

      c.fillStyle = "#0f172a";
      c.font = w < 460 ? "600 9.5px system-ui, sans-serif" : "600 11.5px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillText(n.name, cx, cy - 3);
      c.fillStyle = "#475569";
      c.font = w < 460 ? "8.5px system-ui, sans-serif" : "9.5px system-ui, sans-serif";
      c.fillText(
        data.has_cycle || narrow ? `${n.dur.toFixed(1)} ms` : `${n.dur.toFixed(1)} | slack ${n.slack.toFixed(1)}`,
        cx,
        cy + 12,
      );
    });
    c.textAlign = "left";
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
