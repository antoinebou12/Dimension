// How a mesh gets its map: charts grow, each gets flat, and all of them go into a square.

import { MODELS, angleTone, modelOptions, square, unpackAtlas } from "../atlas.js";
import { box, letters, sheet } from "../flat.js";
import { count, percent } from "../mesh.js";
import { Textured, tone } from "../textured.js";
import { caption, choice, controls, digits, h, player, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

/** The most steps for the growing and for the packing. */
const GROW = 9;
const PACK = 12;
/** The rounds stop when the energy hardly gets smaller. */
const ENOUGH = 0.01;

export function mount(root, { UvAtlas }) {
  const model = choice(root, "Model", modelOptions, "duck", () => build());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "pair" }, left, right));
  const view = new View(stage(left, "The model with its charts", "grab"), { target: [0, 0.32, 0], fit: [1.75, 1.3], yaw: 0.45, pitch: 0.25 });
  const flat = sheet(right, "The charts, one flat chart, or the packed map");
  const steps = player(root, { label: "Step", interval: 0.55, onChange: () => color() });
  const say = caption(root);
  const row = controls(root);
  const bend = row.slider("Sharpest bend in a chart", { min: 20, max: 90, step: 5, value: 55, format: (v) => `${v}°` }, () => build());

  const drawer = new Textured();
  const [skin, lines] = [drawer.layer(), drawer.layer()];
  let atlas = null;
  let charts = [];
  let plan = [];
  let dirty = true;

  function build() {
    const { target, fit } = MODELS[model.value];
    Object.assign(view, { target, fit });
    view.resize();
    const source = new UvAtlas(model.value, "unwrap", bend.value);
    const chart = source.chart(largest(source.charts()));
    const rounds = flatten(chart);
    chart.free();
    atlas = unpackAtlas(source);
    charts = Array.from({ length: atlas.numbers.charts }, () => ({ triangles: [], box: [1, 1, 0, 0] }));
    atlas.charts.forEach((c, t) => {
      const own = charts[c];
      own.triangles.push(t);
      for (const v of atlas.triangles.subarray(3 * t, 3 * t + 3)) {
        const [x, y] = atlas.uvs.subarray(2 * v, 2 * v + 2);
        own.box = [Math.min(own.box[0], x), Math.min(own.box[1], y), Math.max(own.box[2], x), Math.max(own.box[3], y)];
      }
    });
    // The packing takes the longest box first.
    const long = ({ box: [x0, y0, x1, y1] }) => Math.max(x1 - x0, y1 - y0);
    const order = charts.map((_, i) => i).sort((a, b) => long(charts[b]) - long(charts[a]) || a - b);

    const far = atlas.rings.reduce((a, b) => Math.max(a, b), 0);
    const grow = Math.min(GROW, far + 1);
    const pack = Math.min(PACK, order.length);
    plan = [
      ...Array.from({ length: grow }, (_, i) => ({ kind: "grow", ring: Math.round((far * i) / Math.max(1, grow - 1)) })),
      ...rounds.map((round) => ({ kind: "flat", ...round })),
      ...Array.from({ length: pack }, (_, i) => ({ kind: "pack", placed: new Set(order.slice(0, Math.ceil((order.length * (i + 1)) / pack))) })),
    ];
    skin.set(atlas.positions, atlas.uvs, atlas.triangles);
    lines.edges(atlas.positions, atlas.uvs, atlas.borders);
    steps.setMax(plan.length - 1);
    color();
  }

  function largest(all) {
    const sizes = new Map();
    for (const c of all) sizes.set(c, (sizes.get(c) ?? 0) + 1);
    return [...sizes].reduce((a, b) => (b[1] > a[1] ? b : a))[0];
  }

  /** The chart after 0, 1, 2, 4, … rounds. */
  function flatten(chart) {
    const [triangles, source] = [chart.triangles(), new Set(chart.source())];
    const out = [];
    let first = 0;
    for (let rounds = 0; rounds < 1e4; rounds = rounds ? 2 * rounds : 1) {
      const all = chart.flatten(rounds);
      const corners = all.length - 1 - triangles.length / 3;
      const energy = all.at(-1);
      first ||= energy;
      const last = out.at(-1);
      if (last && last.energy - energy <= ENOUGH * energy && rounds > 8) break;
      out.push({ rounds, energy, left: first ? energy / first : 0, triangles, source, uvs: all.subarray(0, corners), stretch: all.subarray(corners, -1) });
      if (energy <= 1e-9) break;
    }
    return out;
  }

  const now = () => plan[steps.step] ?? plan.at(-1);

  function color() {
    const step = now();
    if (!step) return;
    const quiet = mix(colors.shape, colors.stage, 0.25);
    skin.tint((t) => {
      const chart = atlas.charts[t];
      if (step.kind === "grow") return atlas.rings[t] <= step.ring ? tone(chart) : quiet;
      if (step.kind === "flat") return step.source.has(t) ? tone(chart) : quiet;
      return step.placed.has(chart) ? tone(chart) : quiet;
    });
    dirty = true;
  }

  const fill = (c, points, color) => {
    c.beginPath();
    points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.closePath();
    c.fillStyle = color;
    c.fill();
    c.strokeStyle = fade(colors.ink, 0.25);
    c.lineWidth = 0.5;
    c.stroke();
  };

  /** How much of the model each of the largest charts has so far. */
  function drawGrowth({ ring }) {
    const c = flat.context;
    const all = atlas.charts.length;
    const reached = charts.map(({ triangles }, i) => [i, triangles.filter((t) => atlas.rings[t] <= ring).length / all, triangles.length / all]);
    const shown = reached.sort((a, b) => b[2] - a[2]).slice(0, 10);
    const high = Math.min(34, (flat.height - 70) / shown.length);
    const most = shown[0][2];
    letters(c, "Triangles in each chart", 16, 22, { align: "left" });
    shown.forEach(([i, part, whole], k) => {
      const wide = flat.width - 32;
      const y = 42 + k * high;
      box(c, 16, y, (wide * whole) / most, high - 8, { stroke: colors.line, line: 1 });
      box(c, 16, y, (wide * part) / most, high - 8, { fill: tone(i) });
    });
    const hidden = charts.length - shown.length;
    if (hidden > 0) letters(c, `and ${hidden} smaller ones`, 16, 50 + shown.length * high, { align: "left", color: colors.muted, weight: 400 });
  }

  function drawChart({ uvs, triangles, stretch }) {
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (let i = 0; i < uvs.length; i += 2) {
      [x0, x1] = [Math.min(x0, uvs[i]), Math.max(x1, uvs[i])];
      [y0, y1] = [Math.min(y0, uvs[i + 1]), Math.max(y1, uvs[i + 1])];
    }
    const scale = Math.min((flat.width - 32) / (x1 - x0), (flat.height - 32) / (y1 - y0));
    const at = (v) => [flat.width / 2 + (uvs[2 * v] - (x0 + x1) / 2) * scale, flat.height / 2 - (uvs[2 * v + 1] - (y0 + y1) / 2) * scale];
    for (let t = 0; t < stretch.length; t++) fill(flat.context, [0, 1, 2].map((k) => at(triangles[3 * t + k])), angleTone(stretch[t]));
  }

  function drawPacked({ placed }) {
    const c = flat.context;
    const area = square(flat);
    box(c, area.x, area.y, area.side, area.side, { fill: mix(colors.stage, colors.shape, 0.18), stroke: colors.line, radius: 0 });
    for (const i of placed) {
      const { triangles, box: [x0, y0, x1, y1] } = charts[i];
      for (const t of triangles) {
        fill(c, [0, 1, 2].map((k) => {
          const v = atlas.triangles[3 * t + k];
          return area.at([atlas.uvs[2 * v], atlas.uvs[2 * v + 1]]);
        }), tone(i));
      }
      const [a, b] = [area.at([x0, y0]), area.at([x1, y1])];
      box(c, a[0], a[1], b[0] - a[0], b[1] - a[1], { stroke: fade(colors.ink, 0.55), line: 1, radius: 0 });
    }
  }

  function draw() {
    const step = now();
    view.clear();
    drawer.draw(view, [{ layer: skin }, { layer: lines, lift: 0.002, color: colors.ink, width: 1.5, alpha: step.kind === "grow" && step !== plan.findLast((s) => s.kind === "grow") ? 0 : 1 }]);
    view.flush();
    flat.clear();
    if (step.kind === "grow") {
      drawGrowth(step);
      say(`1. Charts. Each chart starts in its middle and takes one neighbor after the other. It stops at bends of more than ${bend.value}°, and where it meets another chart. ${count(charts.length)} charts cover the model.`);
    } else if (step.kind === "flat") {
      drawChart(step);
      say(step.rounds === 0
        ? "2. Flatten. This is the shadow of the largest chart on a plane. Orange triangles have wrong angles."
        : `2. Flatten. After ${count(step.rounds)} ${step.rounds === 1 ? "round" : "rounds"} of conjugate gradients, ${digits(100 * step.left, 2)} % of the energy is left. Less energy means better angles.`);
    } else {
      drawPacked(step);
      say(`3. Pack. ${count(step.placed.size)} of ${count(charts.length)} charts have a place, the longest ones first. Each is turned to its smallest box, and goes where it ends lowest. At the end, ${percent(atlas.numbers.used)} of the picture are used.`);
    }
    dirty = false;
  }

  build();
  return {
    redraw: color,
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty || flat.dirty) {
        view.dirty = flat.dirty = false;
        draw();
      }
    },
  };
}
