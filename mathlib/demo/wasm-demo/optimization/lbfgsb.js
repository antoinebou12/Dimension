// L-BFGS-B in a box on a landscape: the direction, the path that bends at the walls, and the walls in use.

import { colors, draggable, fade, mix } from "../../demos/js/view.js";
import { groups, strokePath } from "../../demos/js/fields.js";
import { algorithm, caption, choice, controls, digits, h, legend, player, readouts } from "../../demos/js/ui.js";
import { Land, landOptions } from "./land.js";

const LINES = [
  [0, "which walls hold the search back?", "It stands there, and downhill is outside"],
  [0, "direction = − curvature⁻¹ · slope", "Without the held variables"],
  [0, "*while* the place on the path is not low enough:"],
  [1, "go half as far on the path", "The path bends at the walls"],
  [0, "remember the step and the change of the slope", "They tell the curvature"],
];
const SETS = {
  bowl: { start: [-0.1, 1.25], low: [-1.9, -1.35], high: [0.55, 1.45], bottom: [1.5, -0.35] },
  banana: { start: [-1.25, 1.75], low: [-1.6, 0.25], high: [0.55, 2.15] },
  four: { start: [0.2, 0.4], low: [-2.2, -2.4], high: [2.2, 3.4] },
};
const SIDES = [["left", 0, 0], ["lower", 1, 0], ["right", 0, 1], ["upper", 1, 1]];
const SMALLEST = 0.3;

export function mount(root, lib) {
  const kind = choice(root, "Landscape", landOptions("bowl", "banana", "four"), "bowl", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new Land(left, lib, "A landscape with a box, and a walk that must not leave the box");
  legend(left, [["s3", "Path of this step"], ["muted", "Without the walls"], ["s2", "Wall that holds the search back"], ["ink", "Way so far"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 1.2, onChange: () => explain() });
  const mark = algorithm(side, LINES);
  const out = readouts(side, { height: "Height now", naive: "Height if you ignore the walls and move back" });
  const row = controls(root);
  const stretch = row.slider("Stretch of the bowl", { min: 1, max: 40, value: 9, format: (v) => `${v} : 1` }, () => change());
  const tilt = row.slider("Angle of the bowl", { min: -90, max: 90, value: 38, format: (v) => `${v}°`.replace("-", "−") }, () => change());

  let set = null;
  let visits = [];
  let naive = null;

  function load() {
    set = structuredClone(SETS[kind.value]);
    for (const slider of [stretch, tilt]) slider.input.parentElement.style.display = kind.value === "bowl" ? "" : "none";
    change();
  }

  function change() {
    const { start, low, high, bottom } = set;
    map.show(kind.value, bowl(bottom));
    const inBox = (p) => p.map((v, i) => Math.max(low[i], Math.min(high[i], v)));
    set.start = inBox(start);
    const run = (from, a, b) => groups(map.land.inBox(...from, Float64Array.from(a), Float64Array.from(b)), 10)
      .map(([x, y, height, sx, sy, dx, dy, length, holdX, holdY]) => ({ place: [x, y], height, slope: [sx, sy], direction: [dx, dy], length, held: [holdX, holdY] }));
    visits = run(set.start, low, high);
    const free = run(set.start, [-1e9, -1e9], [1e9, 1e9]).at(-1).place;
    naive = { free, back: inBox(free) };
    naive.height = map.height(naive.back);
    steps.setMax(visits.length - 1, 0);
    explain();
  }

  const bowl = (bottom) => bottom && [stretch.value, (Math.PI * tilt.value) / 180, ...bottom];
  const walls = ({ place, held }) => SIDES.filter(([, i, end]) => held[i] && Math.abs(place[i] - (end ? set.high : set.low)[i]) < 1e-9);

  /** The path of a step, with a place for each part of its length. */
  function path({ place, direction, length }, whole = 1) {
    const at = (t) => place.map((v, i) => Math.max(set.low[i], Math.min(set.high[i], v + t * direction[i])));
    const bends = [0, 1].map((i) => ((direction[i] > 0 ? set.high : set.low)[i] - place[i]) / direction[i]).filter((t) => t > 0 && t < whole * length);
    return [0, ...bends.sort((a, b) => a - b), whole * length].map(at);
  }

  function explain() {
    map.view.dirty = true;
    if (!visits.length) return;
    const now = visits[steps.step];
    const last = steps.step === visits.length - 1;
    LINES.forEach((line, i) => (line[3] = !last && (i !== 3 || now.length < 0.999)));
    mark(true);
    out.set({ height: digits(now.height), naive: digits(naive.height) });
    const names = walls(now).map(([name]) => name);
    const holds = names.length === 2 ? `The ${names.join(" and the ")} wall hold it back.` : names.length ? `The ${names[0]} wall holds it back, so it only moves along the wall.` : "No wall holds it back.";
    if (last) {
      const better = naive.height > now.height + 1e-3 * Math.abs(visits[0].height);
      const end = names.length ? `Done. Downhill is behind the ${names.join(" and the ")} wall, and along the wall the ground is flat.` : "Done. The lowest place is inside of the box, so no wall is needed.";
      return say(`${end}${better ? " The gray point ignored the walls and was moved back at the end. It is higher." : ""}`);
    }
    const bends = path(now).length > 2;
    return say(`${holds} ${bends ? "The straight step would leave the box, so the path bends and goes on along the wall." : now.length < 0.999 ? "The whole step ends too high, so it is made shorter." : "The step ends inside of the box."}`);
  }

  function drawBox() {
    const { view } = map;
    const { low, high } = set;
    const corners = [[low[0], low[1]], [high[0], low[1]], [high[0], high[1]], [low[0], high[1]]];
    const now = visits[steps.step];
    const used = walls(now).map(([name]) => name);
    const edges = { lower: [0, 1], right: [1, 2], upper: [2, 3], left: [3, 0] };
    if (view.flat) {
      const [a, b] = [view.project([low[0], high[1], 0]), view.project([high[0], low[1], 0])];
      view.push(0, (c) => {
        c.beginPath();
        c.rect(0, 0, view.width, view.height);
        c.rect(a[0], a[1], b[0] - a[0], b[1] - a[1]);
        c.fillStyle = fade(mix(colors.stage, colors.ink, 0.35), 0.45);
        c.fill("evenodd");
      });
    }
    for (const [name, [i, j]] of Object.entries(edges)) {
      const active = used.includes(name);
      const color = active ? colors.s2 : colors.ink;
      strokePath(view, [corners[i], corners[j]], color, active ? 5 : 2.5, { lift: 1 });
      view.fence([corners[i], corners[j]].map((p) => [...p, 0]), color, { height: 0.55, alpha: active ? 0.32 : 0.12, lift: active ? 1.5 : 1.2 });
    }
    corners.filter((_, i) => i === 0 || i === 2).forEach((p) => view.dot([...p, 0], 5, colors.ink, { lift: 2 }));
  }

  function draw() {
    const { view } = map;
    map.ground();
    drawBox();
    const now = steps.step;
    const last = now === visits.length - 1;
    const one = visits[now];
    map.way(visits.map(({ place }) => place), now);
    if (!last) {
      const straight = one.place.map((v, i) => v + one.length * one.direction[i]);
      strokePath(view, [one.place, straight], colors.muted, 2.5, { lift: 5, dash: [2, 6], cut: true });
      const way = path(one);
      strokePath(view, way.slice(0, -1), colors.s3, 4, { lift: 6 });
      const [a, b] = way.slice(-2);
      view.arrow([...a, 0], [b[0] - a[0], b[1] - a[1], 0], colors.s3, 4, 7);
    } else {
      const outside = Math.hypot(...naive.free.map((v, i) => v - naive.back[i])) > 1e-3;
      if (outside) {
        strokePath(view, [naive.free, naive.back], colors.muted, 2, { lift: 5, dash: [2, 6], cut: true });
        map.mark(naive.back, "Moved back", colors.muted, { radius: 6, dx: 11, dy: 18 });
      }
    }
    view.dot([...visits[0].place, 0], 5, colors.ink, { lift: 8 });
    map.mark(one.place, now ? "" : "Start", colors.ink, { lift: 10 });
    view.flush();
  }

  const keep = (v, low, high) => Math.max(low, Math.min(high, v));
  draggable(map.view, () => {
    const { low, high, start, bottom } = set;
    const handles = [
      { at: [...start, 0], move: (to) => (set.start = map.relief.inside(to)) },
      { at: [...low, 0], move: (to) => (set.low = map.relief.inside(to).map((v, i) => keep(v, -1e9, high[i] - SMALLEST))) },
      { at: [...high, 0], move: (to) => (set.high = map.relief.inside(to).map((v, i) => keep(v, low[i] + SMALLEST, 1e9))) },
    ];
    if (bottom) handles.push({ at: [...bottom, 0], move: (to) => (set.bottom = map.relief.inside(to)) });
    return handles.map(({ at, move }) => ({ at, move: (to) => {
      move(to);
      change();
    } }));
  });

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
