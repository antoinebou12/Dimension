/** Which of four points is the nearest? Each place has the color of its winner, and in 3D the distance is the height. */
import { colors, mix } from "../../demos/js/view.js";
import { clamp } from "../../demos/js/math.js";
import { caption, choice, h } from "../../demos/js/ui.js";
import { Space, blend } from "../linear/space.js";
import { METRICS, TITLES, fixed, measures } from "./measure.js";

/** Each of them wins once. */
const SHOPS = [[1.7, -1], [-4.1, 0.4], [0.8, 1.3], [-4.5, -3]];
const NAMES = ["A", "B", "C", "D"];
const [LEFT, RIGHT, LOW, HIGH] = [-7.2, 5.8, -4.1, 3.1];
const [COLUMNS, ROWS] = [65, 36];
const PLACES = Array.from({ length: (COLUMNS + 1) * (ROWS + 1) }, (_, i) => [
  LEFT + ((RIGHT - LEFT) * (i % (COLUMNS + 1))) / COLUMNS,
  LOW + ((HIGH - LOW) * Math.floor(i / (COLUMNS + 1))) / ROWS,
]);
const paint = (i) => [colors.s1, colors.s2, colors.s3, colors.s4][i];
const least = (row) => row.indexOf(Math.min(...row));

export function mount(root, lib) {
  const { minkowski, angular } = measures(lib);
  const measure = (key) => (key === "angle" ? angular : (p, q) => minkowski(p, q, METRICS[key]));
  let shops = SHOPS;
  let you = [-1.5, -1];
  let faces = [];

  const bar = h("div", { class: "distance-bar" });
  root.append(bar);
  const way = choice(bar, "How to measure", Object.entries(TITLES), "straight", () => change(true));
  choice(bar, "Picture", [[true, "2D"], [false, "3D"]], true, (on) => {
    space.flat = on;
    aim();
    draw();
  });
  const space = new Space(root, "A map with four points. Each place has the color of its nearest point. Drag the points, or yourself.", {
    handles: () => [
      { at: raise(you, nearness()), level: true, move: (p) => ((you = inside(p)), change(false)) },
      ...shops.map((at, i) => ({ at: raise(at, 0), level: true, move: (p) => ((shops = shops.with(i, inside(p))), change(true)) })),
    ],
  });
  space.view.pitch = 0.75;
  const table = h("table", { class: "distance-table" });
  root.append(h("div", { class: "table-wrap" }, table));
  const say = caption(root);

  const inside = ([x, y]) => [clamp(x, LEFT + 0.3, RIGHT - 0.3), clamp(y, LOW + 0.3, HIGH - 0.3)];
  /** A place with its height in 3D. The angle goes up to 2 only, so its hills are drawn higher. */
  const raise = ([x, y], z) => (space.flat ? [x, y] : [x, y, z * (way.value === "angle" ? 1.4 : 0.5)]);
  const nearness = () => Math.min(...shops.map((shop) => measure(way.value)(you, shop)));

  /** The part of a face where shop i is the nearest. Each corner is `[place, distances]`. */
  function share(corners, i) {
    for (let k = 0; k < shops.length && corners.length; k++) {
      if (k === i) continue;
      corners = corners.flatMap((from, n) => {
        const to = corners[(n + 1) % corners.length];
        const [p, q] = [from[1][i] - from[1][k], to[1][i] - to[1][k]];
        const out = p <= 0 ? [from] : [];
        if (p * q < 0) out.push([blend(from[0], to[0], p / (p - q)), blend(from[1], to[1], p / (p - q))]);
        return out;
      });
    }
    return corners;
  }

  function regions() {
    const far = measure(way.value);
    const all = PLACES.map((place) => [place, shops.map((shop) => far(place, shop))]);
    const best = all.map(([, row]) => least(row));
    faces = [];
    const add = (corners, i) => corners.length > 2 && faces.push({ i, points: corners.map(([[x, y], row]) => [x, y, row[i]]) });
    for (let r = 0; r < ROWS; r++)
      for (let c = 0; c < COLUMNS; c++) {
        const at = r * (COLUMNS + 1) + c;
        const four = [at, at + 1, at + COLUMNS + 2, at + COLUMNS + 1];
        const corners = four.map((n) => all[n]);
        const winners = new Set(four.map((n) => best[n]));
        if (winners.size === 1) add(corners, best[at]);
        else for (const three of [corners.slice(0, 3), [corners[0], corners[2], corners[3]]]) for (const i of shops.keys()) add(share(three, i), i);
      }
  }

  function change(moved) {
    if (moved) regions();
    const rows = Object.keys(TITLES).map((key) => [key, shops.map((shop) => measure(key)(you, shop))]);
    const winner = Object.fromEntries(rows.map(([key, row]) => [key, least(row)]));
    table.replaceChildren(
      h("tr", {}, h("td"), ...NAMES.map((name, i) => h("th", { scope: "col", style: `color: var(--s${i + 1})` }, name))),
      ...rows.map(([key, row]) =>
        h("tr", { class: key === way.value ? "chosen" : "", "data-row": key }, h("th", { scope: "row" }, TITLES[key]),
          ...row.map((x, i) => h("td", i === winner[key] ? { class: "winner", style: `--own: var(--s${i + 1})` } : {}, fixed(x))))),
    );
    const others = Object.keys(TITLES).filter((key) => winner[key] !== winner[way.value]);
    const name = NAMES[winner[way.value]];
    say(`${{
      streets: `Along streets, you are nearest to ${name}. The borders have corners, because the way to each point goes along the axes.`,
      straight: `On a straight line, you are nearest to ${name}. Each border runs exactly in the middle between two points, so it is straight.`,
      king: `For a chess king, you are nearest to ${name}. Only the longest side of the way counts.`,
      angle: `Seen from the origin O, ${name} lies most in your direction. How far away it is does not matter, so the areas are slices of a cake.`,
    }[way.value]} ${others.length ? `With ${others.length === 1 ? "one other way" : `${others.length} other ways`} to measure, another point wins.` : "Here all ways to measure agree."}`);
    aim();
    draw();
  }

  function aim() {
    space.aim(space.flat ? [[LEFT, LOW], [RIGHT, HIGH]] : [LEFT, RIGHT].flatMap((x) => [LOW, HIGH].map((y) => [x, y, 1])));
  }

  function draw() {
    space.start();
    const far = measure(way.value);
    const top = Math.max(...faces.flatMap(({ points }) => points.map((p) => p[2])));
    for (const { i, points } of faces) {
      const mean = points.reduce((sum, p) => sum + p[2], 0) / points.length / top;
      const fill = mix(paint(i), colors.stage, space.flat ? 0.68 : 0.2 + 0.6 * mean);
      space.polygon(points.map((p) => raise(p, p[2])), { fill, stroke: fill, width: 0.8, lift: space.flat ? -100 : 0 });
    }
    const near = least(shops.map((shop) => far(you, shop)));
    if (way.value === "angle") {
      const zero = raise([0, 0], 0);
      if (space.flat) for (const [p, color] of [[you, colors.ink], [shops[near], paint(near)]]) space.line(zero, p, color, 2, { dash: [5, 4] });
      space.dot(zero, colors.muted, { radius: 4, lift: 60 });
      space.label(space.pixel(zero, 0, 16), "O", colors.ink);
    } else if (space.flat) space.line(you, shops[near], paint(near), 3, { lift: 1 });
    shops.forEach((shop, i) => {
      const p = raise(shop, 0);
      space.handle(p, paint(i));
      space.dot(p, paint(i), { radius: 7, lift: 60 });
      space.label(space.pixel(p, 0, -20), NAMES[i], paint(i));
    });
    const own = raise(you, nearness());
    space.handle(own, colors.ink);
    space.dot(own, colors.ink, { radius: 7, lift: 60 });
    space.label(space.pixel(own, 0, -20), "you", colors.ink);
    space.finish();
  }

  change(true);
  return {
    frame(dt) {
      if (space.tick(dt)) draw();
    },
    redraw: draw,
  };
}
