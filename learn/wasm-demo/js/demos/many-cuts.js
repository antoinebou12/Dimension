// A ball runs around a circle in a block and takes away material, 50 cuts in a row.

import { View, colors } from "../view.js";
import { lineChart } from "../chart.js";
import { Solids, solid } from "../solids.js";
import { caption, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { vectors } from "../math.js";
import { count, split } from "../mesh.js";

const CUTS = 50;
const RADIUS = 0.15;

export function mount(root, { TriMesh }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A block with a round groove that a ball cuts step by step"), { fit: [1.05, 0.95], yaw: 0.6, pitch: 0.62 });
  const solids = new Solids(view);
  legend(left, [["s1", "Block"], ["s2", "Cut faces"], ["s3", "The ball"]]);
  const steps = player(left, { label: "Cut", interval: 0.09, onChange: () => (dirty = true) });
  const say = caption(left);
  const bar = controls(right);
  const detail = bar.select("Ball", [["1", "80 triangles"], ["2", "320 triangles"], ["3", "1280 triangles"]], "2", () => restart());
  const numbers = readouts(right, { triangles: "Triangles", volume: "Volume", open: "Open edges", time: "This cut", total: "All cuts so far" });
  const chart = lineChart(right, { title: "Time for each cut", x: "Cut", y: "Time (ms)", height: 210 });

  let states = [];
  let ball = null;
  let tool = null;
  let shown = null;
  let dirty = true;

  const angle = (i) => (2 * Math.PI * i) / CUTS;
  const center = (i) => [0.3 * Math.cos(angle(i)), 0.5, 0.3 * Math.sin(angle(i))];

  function restart() {
    states.forEach((s) => s.mesh.free());
    ball?.free();
    ball = TriMesh.ball(RADIUS, Number(detail.value));
    if (tool) solids.free(tool);
    tool = solid(vectors(ball.positions), ball.indices);
    states = [measure(TriMesh.cuboid([0.5, 0.5, 0.5]), 0)];
    steps.restart();
    steps.setMax(CUTS);
    say("Each cut starts from the result of the one before. If one of them left a tiny hole, all later cuts would fail.");
    dirty = true;
  }

  const measure = (mesh, time) => ({ mesh, time, triangles: mesh.indices.length / 3, volume: mesh.volume, open: mesh.openEdges });

  /** Makes sure that the first `n` cuts are done. */
  function work(n) {
    while (states.length <= n) {
      const at = ball.moved(center(states.length - 1));
      const start = performance.now();
      const mesh = states.at(-1).mesh.subtract(at);
      states.push(measure(mesh, performance.now() - start));
      at.free();
    }
  }

  function draw() {
    const { step } = steps;
    work(step);
    const state = states[step];
    if (shown?.state !== state) {
      if (shown) solids.free(shown.look);
      // Triangles on a side of the old block are not from a cut.
      const old = (t) => [0, 1, 2].some((k) => [0.5, -0.5].some((side) => t.every((p) => Math.abs(p[k] - side) < 1e-5)));
      shown = { state, look: solid(vectors(state.mesh.positions), state.mesh.indices, (t) => !old(t)) };
      numbers.set({
        triangles: count(state.triangles),
        volume: state.volume.toFixed(4),
        open: state.open,
        time: step ? `${digits(state.time, 2)} ms` : "–",
        total: `${digits(states.slice(0, step + 1).reduce((sum, s) => sum + s.time, 0), 3)} ms`,
      });
      const done = states.slice(1).map((s, i) => [i + 1, s.time]);
      if (done.length > 1) chart.update({ series: [{ name: "Time", color: "s1", points: done }], marker: step || null });
    }
    view.clear();
    const items = [{ mesh: shown.look, color: colors.s1, core: colors.s2 }];
    if (step < CUTS) items.push({ mesh: tool, place: center(step), color: colors.s3 });
    solids.draw(items);
    view.flush();
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
