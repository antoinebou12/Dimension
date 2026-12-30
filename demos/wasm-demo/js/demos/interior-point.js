// Two walks to the cheapest place of a region: through the inside, and along the corners.

import { colors, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { REGIONS, RegionMap, degrees, radians } from "../region-map.js";
import { lineChart } from "../chart.js";
import { algorithm, caption, choice, controls, digits, h, legend, player, readouts } from "../ui.js";

const MOST = 60;
/** The chart ends here, because smaller costs are only rounding. */
const SMALL = 1e-9;
const LINES = [
  [0, "*if* close to the central path: make the weight smaller", "Otherwise aim at the same place again"],
  [0, "jump with *Newton* towards the path"],
  [0, "stop the jump short of the first wall", "The jump was too long"],
  [0, "gap = sum of price · room over all walls"],
];

export function mount(root, { Region }) {
  const kind = choice(root, "Region", REGIONS, "corners", () => change());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new RegionMap(left, "A region between walls, with a walk through its inside and a walk along its corners to the cheapest place");
  legend(left, [["s1", "Through the inside"], ["s2", "Along the corners"], ["muted", "Central path"], ["ink", "Star: the cheapest place"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.9, onChange: () => explain() });

  const lines = LINES.map((line) => [...line]);
  const mark = algorithm(side, lines);
  const out = readouts(side, { weight: "Weight of the barrier", gap: "Gap: at most this far from the best cost", part: "Part of the jump", corners: "Corner walk" });

  const row = controls(root);
  const part = row.slider("Part of the weight that stays", { min: 0.02, max: 0.5, step: 0.02, value: 0.1, format: (v) => v.toFixed(2) }, () => change());
  const turn = row.slider("Direction where it gets cheaper", { min: 0, max: 359, value: 28, format: (v) => `${v}°` }, () => change());
  const sides = row.slider("Number of walls", { min: 3, max: 60, value: 24 }, () => change());
  const chart = lineChart(root, { title: "Cost above the cheapest place", x: "Steps", y: "Cost", log: true, height: 230 });

  let region = null;
  let start = [-1.1, -0.35];
  let walk = [];
  let corners = [];
  let path = [];

  function change() {
    region?.free();
    sides.input.parentElement.style.display = kind.value === "many" ? "" : "none";
    region = new Region(kind.value, sides.value, radians(turn.value));
    start = Array.from(region.inside(...start));
    map.show(region, radians(turn.value));
    walk = groups(region.walk(...start, 0.5, part.value, MOST), 8).map(([x, y, weight, gap, above, dx, dy, taken]) =>
      ({ place: [x, y], weight, gap, above, jump: [dx, dy], part: taken }));
    corners = groups(region.corners(...start), 3);
    path = groups(region.path(Float64Array.from({ length: 80 }, (_, i) => 30 * 0.8 ** i)), 2);
    steps.setMax(Math.max(walk.length, corners.length) - 1, 0);
    explain();
  }

  function explain() {
    map.view.dirty = true;
    if (!walk.length) return;
    const now = Math.min(steps.step, walk.length - 1);
    const at = Math.min(steps.step, corners.length - 1);
    const last = now === walk.length - 1;
    const { weight, gap, part: taken } = walk[now];
    const short = !last && taken < 0.999;
    const weaker = !last && walk[now + 1].weight < weight;
    lines.forEach((line, i) => (line[3] = !last && [weaker, true, short, true][i]));
    mark(true);
    const there = corners.findIndex(([, , above]) => above < SMALL);
    out.set({
      weight: digits(weight, 2), gap: digits(gap, 2), part: last ? "–" : `${Math.round(100 * taken)}%`,
      corners: corners.length === 0 ? "no corners" : at >= there ? `done after ${there}` : `step ${at} of ${there}`,
    });
    const points = (values) => values.map((v, i) => [i, Math.max(v, SMALL)]);
    const series = [{ name: "Through the inside", color: "s1", points: points(walk.map((stop) => stop.above)) }];
    if (corners.length) series.push({ name: "Along the corners", color: "s2", points: points(corners.map(([, , above]) => above)) });
    chart.update({ marker: steps.step, series });
    if (last && steps.step >= corners.length - 1) {
      say(corners.length ? `Both are done: ${walk.length - 1} steps through the inside, and ${there} along the corners. The corner walk ends exactly at the corner. The other one stops when the gap is tiny.`
        : `Done after ${walk.length - 1} steps. A region with round walls has too few corners, so the simplex method cannot be used here.`);
    } else if (now === 0) say("The walk starts somewhere inside. The colors show the cost together with the barrier: the ground gets high at the walls.");
    else say(short ? `The jump of Newton's method would end behind a wall, so only ${Math.round(100 * taken)}% of it is taken.` : last ? "The walk through the inside is done. The corner walk still needs some steps." : weaker ? "The walk is close to the path, so the barrier gets weaker, and the jump goes to a place closer to the wall." : "The walk is still too far from the path. It aims at the same place once more.");
  }

  function draw() {
    const { view } = map;
    const now = Math.min(steps.step, walk.length - 1);
    map.ground(walk[now].weight);
    strokePath(view, path, colors.muted, 2, { lift: 1, dash: [2, 6] });
    map.star();
    if (corners.length) {
      const at = Math.min(steps.step, corners.length - 1);
      strokePath(view, corners, fade(colors.s2, 0.35), 3, { lift: 2 });
      strokePath(view, corners.slice(0, at + 1), colors.s2, 5, { lift: 3 });
      corners.slice(0, at + 1).forEach((p) => view.dot([p[0], p[1], 0], 4.5, colors.s2, { lift: 4 }));
      view.dot([corners[at][0], corners[at][1], 0], 8, colors.s2, { lift: 14 });
    }
    const places = walk.map(({ place }) => place);
    strokePath(view, places.slice(0, now + 1), colors.s1, 3, { lift: 6 });
    places.slice(0, now).forEach((p) => view.dot([...p, 0], 4, colors.s1, { lift: 7 }));
    const { place, jump } = walk[now];
    if (Math.hypot(...jump) * view.scale > 6) view.arrow([...place, 0], [...jump, 0], fade(colors.s1, 0.6), 2, 6);
    view.dot([...place, 0], 8, colors.s1, { lift: 15 });
    view.flush();
  }

  map.drag((angle) => {
    turn.value = degrees(angle);
    change();
  }, () => start, (place) => {
    start = place;
    change();
  });
  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
