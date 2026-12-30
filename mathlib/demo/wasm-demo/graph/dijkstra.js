// Dijkstra's algorithm on a map, place by place. In 3D, the roads are strings and somebody lifts the start.

import { colors, fade } from "../../demos/js/view.js";
import { Ground } from "../../demos/js/ground.js";
import { caption, controls, h, legend, player, readouts } from "../../demos/js/ui.js";
import { LETTERS, beside, disc, pointer, sign, stroke, table } from "./net.js";

const HALF = [5.4, 3.2];
/** Minutes for a straight road of length 1. */
const PACE = 2;
const PLACES = [[-4.7, 0.3], [-2.7, 2.2], [-2.9, -1.8], [-0.7, 0.4], [0.5, 2.5], [0.1, -2.3], [2.1, 1], [2.7, -2], [4.7, 0.2]];
/** Two places, and how much slower the road is than a straight one. */
const ROADS = [
  [0, 1, 1], [0, 2, 1], [0, 3, 1.5], [1, 3, 1], [1, 4, 1.2], [2, 3, 1], [2, 5, 1], [3, 6, 1.7], [3, 5, 1], [4, 6, 1], [5, 7, 1],
  [6, 7, 1], [6, 8, 1.4], [7, 8, 1], [4, 8, 1.6],
];
const between = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const list = (words) => (words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words.at(-1)}` : words[0]);

export function mount(root, lib) {
  const places = PLACES.map((p) => [...p]);
  const roads = ROADS.map(([a, b, slow]) => ({ a, b, slow, minutes: 0 }));
  let [start, goal, chosen] = [0, 8, 2];
  let steps = [];
  /** How far the start is above the table, in minutes. */
  let lift = 0;

  const [left, side] = [h("div"), h("div", { class: "waiting-side" })];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Ground(left, "Places and roads with their minutes. Drag a place, or click on it to see the way there. Click on a road to change it.", {
    className: "graph-stage", target: [0, 0, 0], fit: HALF, tall: 1.5, yaw: 0.28, pitch: 0.5, solid: false,
  });
  legend(left, [["s1", "Done, the minutes are final"], ["s2", "Waiting, may get shorter"], ["s3", "The way"]]);
  const say = caption(left);
  const play = player(left, { label: "Place", interval: 1.3, onChange: () => explain() });
  const lists = h("div", { class: "lists" });
  side.append(lists);
  const out = readouts(side, { way: "Way", minutes: "Minutes" });

  const row = controls(root);
  const names = places.map((_, i) => [String(i), LETTERS[i]]);
  const from = row.select("Start", names, "0", (v) => {
    start = Number(v);
    search();
  });
  const to = row.select("Goal", names, "8", (v) => {
    goal = Number(v);
    explain();
  });
  const nameOf = (road) => `${LETTERS[road.a]} to ${LETTERS[road.b]}`;
  const which = row.select("Road", roads.map((road, i) => [String(i), nameOf(road)]), String(chosen), (v) => choose(Number(v)));
  const minutes = row.slider("Its minutes", { min: 1, max: 30, value: 12 }, (v) => {
    const road = roads[chosen];
    road.slow = v / (PACE * length(road));
    search();
  });

  const length = ({ a, b }) => Math.max(0.1, Math.hypot(places[a][0] - places[b][0], places[a][1] - places[b][1]));

  function choose(i) {
    chosen = i;
    which.value = String(i);
    minutes.value = roads[i].minutes;
    view.dirty = true;
  }

  function search() {
    for (const road of roads) road.minutes = Math.min(30, Math.max(1, Math.round(PACE * road.slow * length(road))));
    minutes.value = roads[chosen].minutes;
    const run = new lib.WasmDijkstraSteps(places.length, new Float64Array(roads.flatMap(({ a, b, minutes: m }) => [a, b, m])), 2, start);
    const nothing = { node: null, dist: places.map((_, i) => (i === start ? 0 : Infinity)), before: places.map(() => -1), waiting: [start] };
    steps = [nothing, ...Array.from(run.nodes(), (node, i) => ({
      node, dist: Array.from(run.distances(i)), before: Array.from(run.before(i)), waiting: Array.from(run.waiting(i)),
    }))];
    run.free();
    play.setMax(steps.length - 1);
    explain();
  }

  const state = () => steps[play.step];
  /** The places that are done after a step, in their order. */
  const done = (n = play.step) => steps.slice(1, n + 1).map((step) => step.node);
  const wayTo = (place, before) => {
    const way = [place];
    while (before[way[0]] >= 0) way.unshift(before[way[0]]);
    return way;
  };

  function explain() {
    if (!steps.length) return;
    view.dirty = true;
    const { node, dist, before, waiting } = state();
    const last = steps[play.step - 1];
    const changed = (i) => last && dist[i] < last.dist[i];
    const lines = (ids, waits) => ids.map((i, n) => h("tr", { "aria-current": waits && n === 0 },
      h("td", {}, LETTERS[i]),
      h("td", {}, String(dist[i]), ...(waits && changed(i) && Number.isFinite(last.dist[i]) ? [" ", h("s", {}, String(last.dist[i]))] : [])),
      h("td", {}, before[i] < 0 ? "" : `over ${LETTERS[before[i]]}`)));
    const part = (title, key, ids, waits) => h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${key})` }), title),
      h("table", { class: "rows", "aria-label": title }, h("tbody", {}, ...lines(ids, waits))));
    lists.replaceChildren(part("Waiting, nearest first", "s2", waiting, true), part("Done", "s1", done(), false));

    const arrived = done().includes(goal);
    out.set({ way: arrived ? wayTo(goal, before).map((i) => LETTERS[i]).join(" ") : "–", minutes: arrived ? dist[goal] : "–" });
    if (node === null) return say(`Only the start ${LETTERS[start]} is in the list, with 0 minutes. Nothing is known about the other places.`);
    const found = roads.flatMap(({ a, b, minutes: m }) => (a === node ? [[b, m]] : b === node ? [[a, m]] : []));
    const better = found.filter(([i]) => changed(i));
    const worse = found.filter(([i]) => !changed(i) && waiting.includes(i));
    const text = [`${LETTERS[node]} is the nearest place in the list, so its ${dist[node]} minutes are final.`];
    if (better.length) text.push(`Over ${LETTERS[node]}, ${list(better.map(([i, m]) => `${LETTERS[i]} takes ${dist[node]} + ${m} = ${dist[i]}${Number.isFinite(last.dist[i]) ? ` instead of ${last.dist[i]}` : ""}`))}.`);
    if (worse.length) text.push(`${list(worse.map(([i, m]) => `${dist[node]} + ${m} is not better for ${LETTERS[i]}`))}.`);
    if (!better.length && !worse.length) text.push(waiting.length ? "All its neighbors are done." : "The list is empty, and all ways are known.");
    say(text.join(" "));
  }

  const highest = () => Math.max(1, ...steps.at(-1).dist.filter(Number.isFinite)) * 1.06;
  /** How far the start has to be up at a step. At the end, the last place leaves the table too. */
  const goalLift = () => {
    const { node, dist } = state();
    if (node === null) return 0;
    return play.step === steps.length - 1 ? highest() : dist[node];
  };
  const up = (i) => Math.max(0, lift - state().dist[i]);
  const spot = (i, minutesUp = up(i)) => view.above(...places[i], minutesUp / highest());

  /** The pixels of a road. A loose string sags, and lies in a curve on the table. */
  function string({ a, b, minutes: m }) {
    if (view.flat) return [spot(a), spot(b)].map((p) => view.project(p));
    const [p, q] = [up(a), up(b)];
    const loose = Math.max(0, 1 - Math.abs(p - q) / m) * view.part;
    const [dx, dy] = [places[b][0] - places[a][0], places[b][1] - places[a][1]];
    const n = loose < 1e-3 ? 1 : 24;
    return Array.from({ length: n + 1 }, (_, i) => {
      const t = i / n;
      const [x, y] = between(places[a], places[b], t);
      const curve = 0.07 * loose * Math.sin(2 * Math.PI * t);
      const height = p + (q - p) * t - 2.4 * loose * Math.min(m, Math.max(p, q)) * t * (1 - t);
      return view.project(view.above(x - curve * dy, y + curve * dx, Math.max(0, height) / highest()));
    });
  }

  function draw() {
    view.clear();
    table(view, HALF, 0.8);
    const { node, dist, before, waiting } = state();
    const finished = new Set(done());
    const way = finished.has(goal) ? wayTo(goal, before) : [];
    const onWay = (a, b) => way.some((place, i) => i && ((place === a && way[i - 1] === b) || (place === b && way[i - 1] === a)));
    const small = view.width < 480;
    roads.forEach((road, i) => {
      const { a, b, minutes: m } = road;
      const pixels = string(road);
      const child = before[a] === b ? a : before[b] === a ? b : -1;
      const color = onWay(a, b) ? colors.s3 : child < 0 ? fade(colors.ink, 0.3) : finished.has(child) ? colors.s1 : colors.s2;
      const width = onWay(a, b) ? 6 : child < 0 ? 2 : 4;
      stroke(view, pixels, color, width, { lift: child < 0 ? 0 : 5, dash: child >= 0 && !finished.has(child) ? [8, 7] : [] });
      const middle = pixels.length > 2 ? pixels[12] : between(pixels[0], pixels[1], 0.5);
      road.sign = middle;
      road.pixels = pixels;
      // On a phone, there is only space for the numbers of the tight strings.
      if (small && !view.flat && child < 0 && i !== chosen) return;
      sign(view, middle, String(m), { frame: i === chosen ? colors.ink : null, color: node === a || node === b ? colors.ink : colors["ink-2"], size: small ? 11 : 12 });
    });
    if (!view.flat && lift > 0) ruler(small);
    const at = places.map((_, i) => view.project(spot(i)));
    const taken = [...roads.map((road) => road.sign), ...at];
    places.forEach((_, i) => {
      const known = Number.isFinite(dist[i]);
      if (!view.flat && up(i) > 0) stroke(view, [view.project([...places[i], 0]), at[i]], fade(colors.ink, 0.25), 1, { lift: -5, dash: [2, 4] });
      const color = finished.has(i) ? (way.includes(i) ? colors.s3 : colors.s1) : waiting.includes(i) ? colors.s2 : colors.muted;
      disc(view, at[i], LETTERS[i], color, { radius: small ? 10 : 13, ring: i === node ? colors.ink : i === goal ? colors.s3 : null, hollow: !finished.has(i) && !waiting.includes(i) });
      if (!known) return;
      const label = beside(at[i], taken.filter((p) => p !== at[i]), small ? 22 : 28, places[i][1] > 1 ? -1 : 1);
      taken.push(label);
      sign(view, label, `${dist[i]}`, { color, lift: 58, size: small ? 13 : 15 });
    });
    view.flush();
  }

  /** Minutes from the start downwards, next to the thread on which it hangs. */
  function ruler(small) {
    const [x, y] = [places[start][0] - 0.45, places[start][1]];
    const at = (m) => view.project(view.above(x, y, Math.max(0, lift - m) / highest()));
    stroke(view, [at(0), at(lift)], colors.muted, 1.5, { lift: -3 });
    for (let m = 0; m <= lift; m += 5) {
      const [a, b] = at(m);
      stroke(view, [[a - 4, b], [a + 4, b]], colors.muted, 1.5, { lift: -3 });
      if (m) sign(view, [a - 14, b], String(m), { color: colors.muted, lift: -2, size: small ? 10 : 11 });
    }
  }

  const near = (points, x, y) => Math.min(...points.map(([a, b]) => Math.hypot(a - x, b - y)));
  pointer(view, {
    find(x, y) {
      const far = places.map((_, i) => near([view.project(spot(i))], x, y));
      const place = far.indexOf(Math.min(...far));
      if (far[place] < 22) return { place, moves: true };
      const off = roads.map(({ pixels, sign: s }) => {
        const dense = pixels?.length > 2 ? pixels : Array.from({ length: 21 }, (_, k) => between(pixels[0], pixels[1], k / 20));
        return Math.min(near(dense, x, y), near([s], x, y) - 8);
      });
      const road = off.indexOf(Math.min(...off));
      return off[road] < 10 ? { road } : null;
    },
    move({ place }, [x, y]) {
      places[place] = [x, y].map((v, i) => Math.max(-HALF[i] + 0.4, Math.min(HALF[i] - 0.4, v)));
      search();
    },
    click({ place, road }) {
      if (road !== undefined) return choose(road);
      goal = place;
      to.value = String(place);
      explain();
    },
  });

  from.value = "0";
  search();
  return {
    redraw: draw,
    frame(dt) {
      play.tick(dt);
      const target = goalLift();
      if (lift !== target) {
        const by = highest() * dt * 1.1;
        lift = Math.abs(target - lift) <= by ? target : lift + Math.sign(target - lift) * by;
        if (view.part) view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
