// The simplex method with two unknowns: a walk over the corners of a region, and the table of each corner.

import { View, colors, draggable, fade, mix } from "../../demos/js/view.js";
import { caption, choice, controls, digits, h, legend, player, stage } from "../../demos/js/ui.js";
import { BEST, ENDLESS, NONE, Tableau, allowed, corners, halves, letter, nameOf, solve, touched } from "./program.js";

const room = { name: "room", free: "free room", a: [1, 0], b: 5 };
const wood = { name: "wood", free: "free wood", a: [2, 1], b: 12 };
const hours = { name: "hours", free: "free hours", a: [1, 1], b: 8 };
const tables = { name: "ordered tables", free: "extra tables", a: [1, 0], b: 2, least: true };
const chairs = { name: "ordered chairs", free: "extra chairs", a: [0, 1], b: 3, least: true };
const CASES = {
  shop: { name: "Workshop", walls: [room, wood, hours] },
  order: { name: "With an order", walls: [room, wood, hours, tables, chairs] },
  none: { name: "No solution", walls: [room, { ...hours, b: 4 }, tables, chairs] },
  endless: { name: "No limit", walls: [room, { name: "stock", free: "free stock", a: [1, -1], b: 3 }] },
};
/** What the picture shows: 0 to this many tables and chairs. */
const [WIDE, HIGH] = [9.4, 9.4];
const BANDS = 9;
const plural = (n, word) => `${digits(n)} ${n === 1 ? word.slice(0, -1) : word}`;

export function mount(root, lib) {
  const kind = choice(root, "Example", Object.entries(CASES).map(([id, { name }]) => [id, name]), "shop", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side simplex" }, left, side));
  const canvas = stage(left, "A region between walls, with the walk of the simplex method from corner to corner", "tall");
  const view = new View(canvas, { flat: true, target: [0.5 * WIDE - 0.45, 0.5 * HIGH - 0.5, 0], fit: [0.5 * WIDE + 0.5, 0.5 * HIGH + 0.5] });
  legend(left, [["s3", "Walk over the corners"], ["s2", "All places with the same money as here"]]);
  const steps = player(left, { label: "Step", interval: 2, onChange: () => explain() });
  side.append(h("h3", {}, "The table of this corner"));
  const tableau = new Tableau(side);
  legend(side, [["s3", "This grows"], ["s2", "This becomes 0 first"]]);
  const say = caption(side);
  const row = controls(root);
  const slider = (name, value) => row.slider(name, { min: 0, max: 10, step: 0.5, value, format: (v) => v.toFixed(1) }, () => change());
  const prices = [slider("Money for a table", 5), slider("Money for a chair", 4)];

  let program = null;
  let states = [];
  let places = [];

  function load() {
    program = { names: ["tables", "chairs"], money: [5, 4], walls: CASES[kind.value].walls.map((wall) => ({ ...wall })) };
    steps.restart();
    change();
  }

  function change() {
    program.money = prices.map((one) => one.value);
    states = solve(lib, program);
    const all = corners(program);
    const middle = [0, 1].map((k) => all.reduce((sum, p) => sum + p[k], 0) / Math.max(1, all.length));
    const angle = ([x, y]) => (Math.atan2(y - middle[1], x - middle[0]) + 2 * Math.PI + 0.75 * Math.PI) % (2 * Math.PI);
    places = all.sort((p, q) => angle(p) - angle(q));
    steps.setMax(states.length - 1, states.length - 1);
    explain();
  }

  const where = (place) => {
    const name = letter(places, place);
    return `${name ? `Corner ${name}: ` : ""}${plural(place[0], "tables")} and ${plural(place[1], "chairs")}`;
  };

  function explain() {
    view.dirty = true;
    if (!states.length) return;
    const now = states[steps.step];
    tableau.show(program, now);
    const here = where(now.place);
    const amount = digits(Math.abs(now.corner));
    if (now.kind === NONE) return say(`${here}. ${amount} ${now.corner === -1 ? "is" : "are"} still missing for the order, and nothing can make this smaller. So no place fits all walls: there is no solution.`);
    const grows = nameOf(program, now.column);
    if (now.kind === ENDLESS) return say(`${here}. In the green column, no row gets smaller when "${grows}" grows. No wall is in the way, so the money has no limit.`);
    if (now.kind === BEST) return say(`${here} give ${amount} of money. The bottom row has no negative number any more, so no step brings more. This is the best place.`);
    const stops = nameOf(program, now.basis[now.row]);
    const next = states[steps.step + 1];
    const still = next && Math.hypot(next.place[0] - now.place[0], next.place[1] - now.place[1]) < 1e-9;
    const what = now.searching ? `The order is not fulfilled yet, ${amount} ${now.corner === -1 ? "is" : "are"} missing. With more "${grows}", less is missing.` : `Each unit of "${grows}" brings ${digits(-now.table.at(-1)[now.column])} of money, so it grows.`;
    return say(`${here}. ${what} "${stops}" becomes 0 first${still ? ", without a step on the picture." : ", and that is the next corner."}`);
  }

  /** The part of a polygon with a · x ≤ b. */
  function cut(points, { a, b }) {
    const far = ([x, y]) => a[0] * x + a[1] * y - b;
    return points.flatMap((p, i) => {
      const q = points[(i + 1) % points.length];
      const [u, v] = [far(p), far(q)];
      const out = u <= 0 ? [p] : [];
      if (u * v < 0) out.push(p.map((c, k) => c + (u / (u - v)) * (q[k] - c)));
      return out;
    });
  }

  const box = [[-3, -3], [2 * WIDE, -3], [2 * WIDE, 2 * HIGH], [-3, 2 * HIGH]];
  const flat = (points) => points.map(([x, y]) => [x, y, 0]);

  /** The line of a wall in the picture, and the middle of its part next to the region. */
  function wallLine({ a, b }, region) {
    const size = Math.hypot(...a);
    const foot = a.map((v) => (v * b) / size ** 2);
    const along = [-a[1] / size, a[0] / size];
    const on = (t) => foot.map((v, i) => v + t * along[i]);
    const inside = ([x, y]) => x >= -0.01 && y >= -0.01 && x <= WIDE && y <= HIGH;
    const all = Array.from({ length: 401 }, (_, i) => (i - 200) * 0.1).filter((t) => inside(on(t)));
    if (!all.length) return null;
    const near = region.filter((p) => Math.abs(a[0] * p[0] + a[1] * p[1] - b) < 1e-6 && inside(p));
    const middle = near.length > 1 ? near[0].map((v, i) => (v + near.at(-1)[i]) / 2) : on((all[0] + all.at(-1)) / 2);
    return { ends: [on(all[0]), on(all.at(-1))], middle };
  }

  function draw() {
    view.clear();
    const now = states[steps.step];
    const region = halves(program).reduce(cut, box);
    const { money, walls } = program;
    const worth = ([x, y]) => money[0] * x + money[1] * y;
    if (region.length) {
      view.polygon(flat(region), { fill: mix(colors.stage, colors.s1, 0.1), lift: -30 });
      const most = Math.max(...region.filter(([x, y]) => x <= WIDE && y <= HIGH).map(worth), 1);
      for (let i = 1; i <= BANDS; i++) {
        const part = cut(region, { a: money.map((v) => -v), b: (-most * i) / (BANDS + 1) });
        if (part.length > 2) view.polygon(flat(part), { fill: mix(colors.stage, colors.s1, 0.1 + 0.045 * i), lift: -30 + i });
      }
    }
    for (let i = 0; i <= 8; i += 2) {
      if (i) view.text([i, 0, 0], String(i), { dx: 0, dy: 18, align: "center", color: colors.muted });
      if (i) view.text([0, i, 0], String(i), { dx: -10, dy: 5, align: "right", color: colors.muted });
    }
    view.line([0, 0, 0], [WIDE, 0, 0], colors.ink, 2, { lift: -5 });
    view.line([0, 0, 0], [0, HIGH, 0], colors.ink, 2, { lift: -5 });
    view.text([WIDE, 0, 0], "Tables", { dx: 0, dy: 36, align: "right", color: colors.muted });
    view.text([0, HIGH, 0], "Chairs", { ...(view.project([0, HIGH, 0])[1] > 20 ? { dx: -20, dy: -8 } : { dx: 8, dy: 10 }), color: colors.muted });
    const held = touched(program, now.place);
    walls.forEach((wall, i) => {
      const line = wallLine(wall, region);
      if (!line) return;
      const [p, q] = line.ends;
      view.line([...p, 0], [...q, 0], colors.ink, held.includes(i) ? 4 : 1.8, { lift: 0 });
      view.dot([...line.middle, 0], 5, colors.ink, { lift: 3 });
      const end = wall.a[1] === 0 ? q[1] > p[1] ? q : p : p[0] > q[0] ? p : q;
      const upright = wall.a[1] === 0;
      const name = wall.least && view.width < 480 ? "ordered" : wall.name;
      view.text([...end, 0], name[0].toUpperCase() + name.slice(1), upright ? { dx: 6, dy: 14 } : wall.a[0] === 0 ? { dx: -4, dy: -8, align: "right" } : { dx: wall.a[1] < 0 ? -10 : Math.min(8, view.width - 8 * wall.name.length - 4 - view.project([...end, 0])[0]), dy: wall.a[1] < 0 ? 24 : -8 });
    });
    // All places with the same money.
    if (Math.hypot(...money) > 0) {
      const size = Math.hypot(...money);
      const along = [-money[1] / size, money[0] / size];
      const at = (t) => [now.place[0] + t * along[0], now.place[1] + t * along[1]];
      const seen = Array.from({ length: 401 }, (_, i) => (i - 200) * 0.08).filter((t) => at(t).every((v, k) => v >= 0 && v <= (k ? HIGH : WIDE)));
      if (seen.length > 1) view.line([...at(seen[0]), 0], [...at(seen.at(-1)), 0], colors.s2, 2.5, { dash: [7, 7], lift: 1 });
    }
    const way = states.slice(0, steps.step + 1).map(({ place }) => place);
    for (let i = 1; i < way.length; i++) view.line([...way[i - 1], 0], [...way[i], 0], colors.s3, 5, { lift: 5 });
    way.slice(0, -1).forEach((p) => view.dot([...p, 0], 5, colors.s3, { lift: 6 }));
    const next = states[steps.step + 1];
    if (next) view.arrow([...now.place, 0], [next.place[0] - now.place[0], next.place[1] - now.place[1], 0], fade(colors.s3, 0.75), 3.5, 7);
    if (now.kind === ENDLESS) {
      const long = 0.96 * Math.min(...now.way.map((v, i) => (v > 0 ? ((i ? HIGH : WIDE) - now.place[i]) / v : Infinity)));
      view.arrow([...now.place, 0], [...now.way.map((v) => long * v), 0], colors.s3, 4, 7);
    }
    const middle = places.length ? [0, 1].map((k) => places.reduce((sum, p) => sum + p[k], 0) / places.length) : [0, 0];
    for (const p of places) {
      const [dx, dy] = p.map((v, i) => v - middle[i]);
      const size = Math.max(1e-6, Math.hypot(dx, dy));
      view.text([...p, 0], letter(places, p), { dx: (-19 * dx) / size, dy: (19 * dy) / size + 5, align: "center" });
    }
    const fits = allowed(program, now.place);
    view.dot([...now.place, 0], 9, fits ? colors.s3 : colors.bad, { lift: 12 });
    if (!fits) view.text([...now.place, 0], "Not allowed", { dx: 14, dy: -12, color: colors.bad });
    view.flush();
  }

  draggable(view, () => {
    const region = halves(program).reduce(cut, box);
    return program.walls.flatMap((wall) => {
      const line = wallLine(wall, region);
      return line ? [{ at: [...line.middle, 0], move: (to) => {
        const b = Math.round(2 * (wall.a[0] * to[0] + wall.a[1] * to[1])) / 2;
        const most = wall.a[0] * wall.a[1] > 0 ? 14 : 8;
        wall.b = Math.max(wall.least ? 0.5 : 1, Math.min(most, b));
        change();
      } }] : [];
    });
  });

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
