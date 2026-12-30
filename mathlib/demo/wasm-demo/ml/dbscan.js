// DBSCAN one circle at a time: first every point counts, then the groups grow. In 3D, the count is the
// height of a landscape.

import { colors, draggable, fade } from "../../demos/js/view.js";
import { Ground } from "../../demos/js/ground.js";
import { lineChart } from "../../demos/js/chart.js";
import { algorithm, caption, choice, controls, h, legend, player, readouts } from "../../demos/js/ui.js";
import { DENSITY, SHAPES } from "./shapes.js";
import { AREA, flat, groupColor, holdStill, inside } from "./points.js";
import { cross, fields, spot } from "./marks.js";
import { islandPalette, islandShape } from "./islands.js";

const EXAMPLES = {
  moons: { name: "Two moons", radius: 0.8, needed: 4 },
  ring: { name: "Ring and spot", radius: 1.1, needed: 4 },
  density: { name: "Dense and thin", radius: 0.45, needed: 5 },
  own: { name: "Empty", radius: 0.8, needed: 4 },
};
const RADII = Array.from({ length: 48 }, (_, i) => 0.05 * (i + 3));
/** Cells of the landscape along its longer side. */
const CORNERS = 150;
/** Points that one draws with the mouse are about this far apart. */
const GAP = 0.35;

const VERDICTS = {
  moons: (groups) => (groups === 2 ? "Each moon is a group. The shape does not matter, only that there is no gap larger than the radius." : ""),
  ring: (groups) => (groups === 2 ? "The ring and the spot in its middle are two groups, although they have the same center." : ""),
  density: () => DENSITY,
  own: () => "",
};
const LINES = [
  [0, "*for each* point:", "", "count"],
  [1, "count who is in its circle", "Core point or not?", "count"],
  [0, "*for each* core point without a group:", "", "first"],
  [1, "start a new group", "", "first"],
  [1, "*while* a core point of it waits:", "", "grow"],
  [2, "all in its circle join", "New core points wait for their turn", "grow"],
  [0, "who is left is noise", "", "end"],
];
const people = (n, one, many) => `${n} ${n === 1 ? one : many}`;

export function mount(root, lib) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, e]) => [id, e.name]), "moons", () => load());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const view = new Ground(left, "Points with the circle around one of them, and the groups that DBSCAN has found so far", { className: "tall", tall: 0.72, yaw: 0.35, pitch: 0.75, solid: false, ...AREA });
  legend(left, [["ink", "Large: core point"], ["muted", "Small: border point"]]);
  left.querySelector(".legend").append(h("li", {}, "× Noise"));
  const numbers = readouts(right, { inside: "In this circle", groups: "Groups", core: "Core", border: "Border", noise: "Noise" });
  const chart = lineChart(right, { title: "Groups for each radius", x: "Radius", y: "Groups", height: 200, format: (v) => (Number.isInteger(v) ? String(v) : "") });
  const mark = algorithm(right, LINES);
  const steps = player(left, { label: "Step", interval: 0.8, onChange: () => ((probe = null), change()) });
  const say = caption(left);
  const row = controls(left);
  const radius = row.slider("Radius", { min: 0.2, max: 2.5, step: 0.05, value: 0.8, format: (v) => v.toFixed(2) }, () => run());
  const needed = row.slider("Points in a circle, at least", { min: 2, max: 12, value: 4 }, () => run());

  let points = [];
  let trace = null;
  let walk = [];
  let counts = [];
  let labels = [];
  /** A point that the reader touches. Its circle is on the picture instead of the one of the step. */
  let probe = null;
  let version = 0;
  let dirty = true;

  function load() {
    const { radius: r, needed: n } = EXAMPLES[example.value];
    points = example.value === "own" ? [] : SHAPES[example.value]();
    [radius.value, needed.value] = [r, n];
    probe = null;
    steps.restart();
    run();
  }

  /** New points or other settings. Who has seen the end stays at the end. */
  function run() {
    const atEnd = walk.length > 0 && steps.step === last();
    trace?.free();
    trace = points.length ? new lib.WasmDbscanSteps(flat(points), radius.value, needed.value) : null;
    walk = Array.from({ length: trace?.length ?? 0 }, (_, k) => {
      const [point, group, ...reached] = trace.step(k);
      return { point, group, reached };
    });
    counts = trace ? Array.from(trace.counts()) : [];
    labels = trace ? Array.from(trace.labels()) : [];
    version++;
    const found = points.length ? lib.dbscanForRadii(flat(points), needed.value, Float64Array.from(RADII)) : [];
    chart.update({ marker: radius.value, series: [{ name: "Groups", color: "s1", points: RADII.map((r, i) => [r, found[2 * i] ?? 0]) }] });
    const kept = probe;
    steps.setMax(last(), atEnd ? last() : Math.min(steps.step, last()));
    probe = kept;
    change();
  }

  /** The start, a circle for each point, a step for each core point, and the end. */
  const last = () => (points.length ? points.length + walk.length + 1 : 0);

  function now() {
    const n = points.length;
    const step = Math.min(steps.step, last());
    if (step === last()) return { phase: "end", grown: walk.length };
    if (step === 0) return { phase: "start", grown: 0 };
    if (step <= n) return { phase: "count", at: step - 1, grown: 0 };
    return { phase: "grow", at: walk[step - n - 1].point, grown: step - n };
  }

  /** What is known about each point at this moment. */
  function known({ phase, at, grown }) {
    const seen = phase === "start" ? -1 : phase === "count" ? at : Infinity;
    const state = points.map((_, i) => ({ core: i <= seen && counts[i] >= needed.value, counted: i <= seen, group: -1, waits: false }));
    for (const { point, group, reached } of walk.slice(0, grown)) {
      Object.assign(state[point], { group, waits: false });
      for (const j of reached) Object.assign(state[j], { group, waits: state[j].core });
    }
    return state;
  }

  function change() {
    dirty = true;
    const { phase, at, grown } = now();
    const i = probe ?? at;
    const all = (test) => labels.reduce((sum, label, k) => sum + (test(label, counts[k] >= needed.value) ? 1 : 0), 0);
    const grew = phase === "grow" || phase === "end";
    numbers.set({
      inside: i === undefined ? "–" : people(counts[i], "point", "points"),
      groups: grew ? new Set(walk.slice(0, grown).map((s) => s.group)).size : "–",
      core: phase === "end" ? all((_, core) => core) : "–",
      border: phase === "end" ? all((label, core) => label >= 0 && !core) : "–",
      noise: phase === "end" ? all((label) => label < 0) : "–",
    });
    mark(phase === "grow" && walk[grown - 2]?.group !== walk[grown - 1].group ? "first" : phase);
    say(describe(phase, i, grown));
  }

  function describe(phase, i, grown) {
    if (!points.length) return "Click into the picture to add points, or draw with the mouse.";
    const enough = i !== undefined && counts[i] >= needed.value;
    if (probe !== null) {
      const who = people(counts[i], "point is", "points are");
      if (enough) return `${who} in this circle, so this is a core point.`;
      return `${who} in this circle, and a core point needs ${needed.value}. ${labels[i] < 0 ? "No core point is in it either, so this point is noise." : "But a core point is in it, so this is a border point of its group."}`;
    }
    if (phase === "start") return `${points.length} points, and nobody knows how many groups. The method only gets a radius, and how many points a circle has to have.`;
    if (phase === "count") {
      const who = people(counts[i], "point is", "points are");
      return `First, every point draws its circle. ${who} in this one, with the one in the middle. ${enough ? `That is at least ${needed.value}, so it is a core point.` : `A core point needs ${needed.value}.`}`;
    }
    if (phase === "grow") {
      const { group, reached } = walk[grown - 1];
      const complete = walk[grown]?.group !== group ? ` No core point is waiting any more, so group ${group + 1} is complete.` : "";
      if (walk[grown - 2]?.group !== group) return `Group ${group + 1} starts at a core point that has no group yet, and everyone in its circle joins.${complete}`;
      return `Now it is the turn of the next core point of group ${group + 1}. ${reached.length ? `Its circle reaches ${people(reached.length, "new point", "new points")}.` : "Everyone in its circle has joined before."}${complete}`;
    }
    const groups = new Set(labels.filter((l) => l >= 0)).size;
    const noise = labels.filter((l) => l < 0).length;
    return `${groups ? people(groups, "group", "groups") : "No group"}, and ${people(noise, "point is", "points are")} noise. ${VERDICTS[example.value](groups)}`;
  }

  /** The land has the color of the nearest point with a group. */
  function groupAt(x, y) {
    let [best, group] = [radius.value ** 2, -1];
    points.forEach((p, i) => {
      const d = (p[0] - x) ** 2 + (p[1] - y) ** 2;
      if (labels[i] >= 0 && d <= best) [best, group] = [d, labels[i]];
    });
    return group;
  }

  function drawLand(grown) {
    const { land } = view;
    view.setShape([version, ...land].join(), () => {
      const [wide, high] = [land[2] - land[0], land[3] - land[1]];
      const [columns, rows] = [wide, high].map((v) => Math.round((CORNERS * v) / Math.max(wide, high)));
      const heights = trace ? trace.density(land, columns, rows, wide / columns) : new Float32Array(columns * rows);
      const most = Math.max(1.6 * needed.value, ...counts);
      return islandShape(land, columns, rows, heights, { needed: needed.value, most, groupAt });
    });
    view.drawShape(islandPalette(new Set(walk.slice(0, grown).map((s) => s.group % 8))));
  }

  function draw() {
    const state = now();
    const { phase, grown } = state;
    const at = probe ?? state.at;
    const all = known(state);
    const colorOf = (i) => (all[i].group >= 0 ? groupColor(all[i].group) : colors.ink);
    view.clear();
    if (view.solid) drawLand(grown);
    else {
      const cores = walk.slice(0, grown);
      const groups = [...new Set(cores.map((s) => s.group))];
      fields(view, groups.map((group) => [groupColor(group), cores.filter((s) => s.group === group).map((s) => points[s.point])]), radius.value);
    }
    if (at !== undefined && points[at]) {
      const enough = counts[at] >= needed.value;
      const color = enough ? colorOf(at) : colors.muted;
      const middle = points[at];
      view.circle(middle, radius.value, { fill: fade(color, 0.16), stroke: color, width: 2.5, lift: 6 });
      for (const j of trace.neighbors(at)) if (j !== at) view.line([...middle, 0], [...points[j], 0], fade(color, 0.6), 1.5, { lift: 7 });
      view.text(view.solid ? [...middle, 0] : [middle[0], middle[1] + radius.value, 0], String(counts[at]), { dx: 0, dy: view.solid ? -13 : -7, align: "center", color: colors.ink });
    }
    points.forEach((p, i) => {
      const { core, counted, group, waits } = all[i];
      const place = [...p, 0];
      const chosen = i === at;
      const size = Math.max(0.65, Math.min(1, view.scale / 44));
      if (phase === "end" && group < 0) cross(view, place, colors["ink-2"], { size: 4 * size });
      else if (group >= 0) spot(view, place, colorOf(i), { radius: size * (core ? 5.5 : 3.6), hollow: waits, chosen });
      else spot(view, place, counted ? colors.ink : colors.muted, { radius: size * (core ? 5 : 3.2), chosen });
    });
    view.flush();
  }

  draggable(view, () => points.map((p, i) => ({
    at: [...p, 0],
    reach: 13,
    move(to) {
      const place = inside(to);
      const moved = Math.hypot(place[0] - p[0], place[1] - p[1]) > 0.02;
      probe = i;
      if (moved) points[i] = place;
      steps.go(last());
      probe = i;
      moved ? run() : change();
    },
  })));
  holdStill(view);

  /** A click adds a point, and on the map a mouse draws a whole trail of them. */
  let trail = null;
  const add = (event) => {
    const place = view.unproject(event);
    if (place[0] < 0 || place[0] > 12 || place[1] < 0 || place[1] > 8) return;
    // A fast hand must not leave gaps.
    const from = trail.last ?? place;
    const count = Math.max(1, Math.round(Math.hypot(place[0] - from[0], place[1] - from[1]) / GAP));
    for (let i = 1; i <= count; i++) points.push(inside([0, 1].map((k) => from[k] + ((place[k] - from[k]) * i) / count)));
    trail.last = place;
    probe = null;
    run();
    steps.go(last());
  };
  const { canvas } = view;
  canvas.addEventListener("pointerdown", (e) => (trail = view.busy ? null : { x: e.clientX, y: e.clientY }));
  canvas.addEventListener("pointermove", (e) => {
    if (!trail || view.solid || Math.hypot(e.clientX - trail.x, e.clientY - trail.y) < 5) return;
    const place = view.unproject(e);
    if (!trail.last || Math.hypot(place[0] - trail.last[0], place[1] - trail.last[1]) > GAP) add(e);
  });
  canvas.addEventListener("pointerup", (e) => {
    if (trail && !trail.last && Math.hypot(e.clientX - trail.x, e.clientY - trail.y) < 5) add(e);
    trail = null;
  });
  canvas.addEventListener("pointercancel", () => (trail = null));

  /** The first circles are slow, and then it gets faster until something new happens. */
  function speed() {
    const { phase, grown } = now();
    if (phase === "count") return steps.step < 5 ? 0.7 : steps.step < 12 ? 3 : 12;
    if (phase !== "grow") return 0.7;
    const { group } = walk[grown - 1];
    const since = grown - walk.findIndex((s) => s.group === group);
    return group === 0 && since < 6 ? 0.7 : since < 2 ? 0.7 : 7;
  }

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt * speed());
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
