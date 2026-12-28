// Live 2D simulation islands demo with Union-Find sleeping and static-body anti-pattern toggle.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const ISLAND_COLORS = ["#2563eb", "#0d9488", "#ea580c", "#9333ea", "#e11d48"];

export function mount(root, { IslandSim }) {
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(left, "Three rigid-body stacks showing colored simulation islands, contact graph edges, and sleeping state.", "wide");
  const say = caption(right);
  const stats = readouts(right, {
    islands: "Active islands",
    sleeping: "Sleeping islands",
    edges: "Contact edges",
  });
  const bar = controls(right);
  bar.button("Poke left stack", () => sim.pokeStack(-3.0, 3.0, 1.4));
  bar.button("Poke middle stack", () => sim.pokeStack(0.0, -2.8, 1.8));
  const bridge = bar.toggle("Add bridge beam", false, () => reset());
  const anti = bar.toggle("Merge through static floor (bug)", false, () => sim.setMergeStatic(anti.checked));
  bar.button("Reset", () => reset());

  const view = new View(canvas, { flat: true });
  let sim = null;

  function reset() {
    sim?.free();
    sim = new IslandSim(bridge.checked);
    sim.setMergeStatic(anti.checked);
    say(anti.checked
      ? "Bug enabled: static floor merges all stacks into 1 giant island so one poke wakes everything."
      : "Let the stacks sleep (dashed outline), then poke one stack to watch only its island wake up.");
    draw();
  }

  function draw() {
    if (!sim) return;
    view.dirty = false;
    const state = JSON.parse(sim.stateJson());
    stats.set({
      islands: String(state.islands),
      sleeping: `${state.sleeping} / ${state.islands}`,
      edges: String(state.edges.length),
    });

    const c = view.context;
    const w = view.width, ht = view.height;
    view.clear();
    const scale = Math.min(w / 11.4, ht / 4.8);
    const sx = (x) => w * 0.5 + x * scale;
    const sy = (y) => ht * 0.86 - y * scale;

    // Contact graph edges.
    c.strokeStyle = "rgba(100, 116, 139, 0.35)";
    c.lineWidth = 1.4;
    c.beginPath();
    for (const [a, b] of state.edges) {
      const ba = state.bodies[a], bb = state.bodies[b];
      if (!ba.static && !bb.static) {
        c.moveTo(sx(ba.x), sy(ba.y));
        c.lineTo(sx(bb.x), sy(bb.y));
      }
    }
    c.stroke();

    // Bodies colored by island ID.
    for (const b of state.bodies) {
      const x = sx(b.x - b.hx);
      const y = sy(b.y + b.hy);
      const bw = b.hx * 2 * scale;
      const bh = b.hy * 2 * scale;
      if (b.static) {
        c.fillStyle = "#475569";
        c.fillRect(x, y, bw, bh);
        continue;
      }
      const col = ISLAND_COLORS[b.island % ISLAND_COLORS.length];
      c.save();
      c.fillStyle = b.sleep ? col + "45" : col + "cc";
      c.strokeStyle = col;
      c.lineWidth = b.sleep ? 1.8 : 2.2;
      if (b.sleep) c.setLineDash([4, 3]);
      c.fillRect(x, y, bw, bh);
      c.strokeRect(x, y, bw, bh);
      c.restore();

      c.fillStyle = b.sleep ? colors.ink : "#ffffff";
      c.font = "600 11px system-ui, sans-serif";
      c.fillText(b.sleep ? `I${b.island} zzz` : `I${b.island}`, sx(b.x) - 12, sy(b.y) + 4);
    }
  }

  reset();
  return {
    redraw: draw,
    frame(dt) {
      if (sim) {
        sim.step(Math.min(dt, 0.02));
        draw();
      }
    },
  };
}
