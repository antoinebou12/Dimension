// The simplex method with three unknowns: a solid body to turn, and the walk along its edges.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { cross, dot, normalize, sub } from "../../demos/js/math.js";
import { caption, choice, controls, digits, h, legend, player, stage } from "../../demos/js/ui.js";
import { BEST, Tableau, corners, halves, nameOf, solve } from "./program.js";

/** Three products, and the body for which the walk of this rule visits every corner. */
const CASES = {
  shop: {
    name: "Three products",
    names: ["tables", "chairs", "shelves"],
    money: [7, 6, 2],
    walls: [
      { name: "room", free: "free room", a: [1, 0, 0], b: 5 },
      { name: "wood", free: "free wood", a: [1, 0, 1], b: 7 },
      { name: "hours", free: "free hours", a: [1, 1, 0], b: 7 },
      { name: "paint", free: "free paint", a: [1, 3, 0], b: 15 },
    ],
    size: [5, 5, 7],
  },
  longest: {
    name: "The longest walk",
    names: ["x", "y", "z"],
    money: [4, 2, 1],
    walls: [
      { name: "wall 1", free: "free 1", a: [1, 0, 0], b: 5 },
      { name: "wall 2", free: "free 2", a: [4, 1, 0], b: 25 },
      { name: "wall 3", free: "free 3", a: [8, 4, 1], b: 125 },
    ],
    size: [5, 25, 125],
  },
};
const HALF = 1.1;
/** Room for the names around the body, in pixels. */
const ROOM = [52, 26];
const worth = (a, b) => a.reduce((sum, v, i) => sum + v * b[i], 0);
/** The three sides that one can see have to differ clearly. */
const sideColor = (normal) => mix(colors.s1, colors.stage, 0.42 + 0.3 * dot(normal, normalize([0.25, 0.85, 0.45])));
/** The middle of some places. */
const mean = (points) => [0, 1, 2].map((k) => points.reduce((sum, p) => sum + p[k], 0) / Math.max(1, points.length));

export function mount(root, lib) {
  const kind = choice(root, "Example", Object.entries(CASES).map(([id, { name }]) => [id, name]), "shop", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side simplex" }, left, side));
  const canvas = stage(left, "A solid body with flat sides. The simplex method walks along its edges to the best corner.", "tall grab");
  const view = new View(canvas, { yaw: 0.52, pitch: 0.4 });
  legend(left, [["s3", "Walk along the edges"], ["s2", "All places with the same money as here"]]);
  const steps = player(left, { label: "Step", interval: 1.6, onChange: () => explain() });
  side.append(h("h3", {}, "The table of this corner"));
  const tableau = new Tableau(side);
  legend(side, [["s3", "This grows"], ["s2", "This becomes 0 first"]]);
  const say = caption(side);
  const row = controls(root);
  const prices = CASES.shop.names.map((name, i) =>
    row.slider(`Money for ${name}`, { min: 0, max: 10, step: 0.5, value: CASES.shop.money[i], format: (v) => v.toFixed(1) }, () => change()));

  let program = null;
  let states = [];
  let places = [];
  let faces = [];
  let edges = [];
  let framed = "";

  function load() {
    const { names, money, walls } = CASES[kind.value];
    program = { names, money: [...money], walls };
    row.row.style.display = kind.value === "shop" ? "" : "none";
    steps.restart();
    change();
  }

  function change() {
    if (kind.value === "shop") program.money = prices.map((one) => one.value);
    states = solve(lib, program);
    places = corners(program);
    const on = ({ a, b }) => places.filter((p) => Math.abs(worth(a, p) - b) < 1e-7 * (1 + Math.abs(b)));
    const sides = halves(program).map(on).filter((points) => points.length > 2);
    faces = sides.map((points) => around(points.map(seen)));
    // Two corners with two common sides have an edge between them.
    edges = places.flatMap((p, i) => places.slice(i + 1).flatMap((q) => {
      const common = sides.flatMap((points, k) => (points.includes(p) && points.includes(q) ? [k] : []));
      return common.length > 1 ? [{ p, q, common }] : [];
    }));
    steps.setMax(states.length - 1, states.length - 1);
    explain();
  }

  /** A place in the picture, with the third unknown as the height. */
  function seen(p) {
    const { size } = CASES[kind.value];
    const [x, y, z] = p.map((v, i) => HALF * ((2 * v) / size[i] - 1));
    return [x, 0.85 * z, -y];
  }

  /** Points of one plane in the order around their middle, and the direction that looks out of the body. */
  function around(points) {
    const middle = mean(points);
    const first = normalize(sub(points[0], middle));
    const normals = points.map((p) => cross(first, sub(p, middle)));
    const normal = normalize(normals.reduce((best, n) => (Math.hypot(...n) > Math.hypot(...best) ? n : best)));
    const second = cross(normal, first);
    const angle = (p) => Math.atan2(dot(sub(p, middle), second), dot(sub(p, middle), first));
    const out = Math.sign(dot(normal, sub(middle, mean(places.map(seen))))) || 1;
    return { points: [...points].sort((p, q) => angle(p) - angle(q)), middle, normal: normal.map((v) => v * out) };
  }

  const list = (place) => place.map((v, i) => `${digits(v)} ${program.names[i]}`).join(", ").replace(/, ([^,]*)$/, " and $1");

  function explain() {
    view.dirty = true;
    if (!states.length) return;
    const now = states[steps.step];
    tableau.show(program, now);
    const amount = digits(now.corner);
    const at = kind.value === "shop" ? list(now.place) : `Corner ${steps.step + 1} of ${places.length}`;
    if (now.kind === BEST) {
      return say(kind.value === "shop" ? `${at} give ${amount} of money. No number in the bottom row is negative, so this corner is the best.`
        : `${at}, the last one. The walk visited every corner of this body, although a single edge leads from the start to the best corner.`);
    }
    const [grows, stops] = [nameOf(program, now.column), nameOf(program, now.basis[now.row])];
    return say(`${at}: ${amount} of money. Now "${grows}" grows, so the walk leaves one side of the body and follows the edge between two others. It stops where "${stops}" becomes 0.`);
  }

  /** The body cut through where all places give this much money. */
  function level(money) {
    const points = [];
    for (const { p, q } of edges) {
      const [u, v] = [worth(program.money, p) - money, worth(program.money, q) - money];
      if (Math.abs(u) < 1e-9 * (1 + money)) points.push(p);
      if (Math.abs(v) < 1e-9 * (1 + money)) points.push(q);
      if (u * v < 0) points.push(p.map((c, k) => c + (u / (u - v)) * (q[k] - c)));
    }
    return points.filter((p, i) => points.findIndex((q) => Math.hypot(...sub(p, q)) < 1e-7) === i);
  }

  /** The end of each axis, a bit outside of the body. */
  const axisEnds = () => CASES[kind.value].size.map((_, i, size) => seen(size.map((v, k) => (k === i ? 1.12 * v : 0))));

  /** Lets the body fill the canvas, with room on all sides also when it turns. */
  function fitBody() {
    const key = [kind.value, view.width, view.height].join();
    if (key === framed) return;
    framed = key;
    const points = [...places.map(seen), ...axisEnds()];
    const ends = [0, 1, 2].map((k) => points.map((p) => p[k]));
    view.target = ends.map((values) => (Math.min(...values) + Math.max(...values)) / 2);
    const { yaw } = view;
    const most = [0, 0];
    for (let i = 0; i < 24; i++) {
      view.yaw = (Math.PI * i) / 12;
      for (const p of points) {
        const [x, y, z] = view.toView(p);
        [x, y].forEach((v, k) => (most[k] = Math.max(most[k], (Math.abs(v) * view.far) / (view.far - z))));
      }
    }
    view.yaw = yaw;
    view.fit = [view.width, view.height].map((size, k) => (most[k] * size) / (size - 2 * ROOM[k]));
    view.resize();
  }

  function draw() {
    fitBody();
    view.clear();
    const now = states[steps.step];
    const eye = view.fromView([0, 0, view.far]).map((v, i) => v + view.target[i]);
    const front = faces.map(({ middle, normal }) => dot(normal, sub(eye, middle)) > 0);
    faces.forEach(({ points, normal }, i) => {
      view.polygon(points, { fill: fade(sideColor(normal), front[i] ? 0.5 : 0.75), lift: front[i] ? 20 : -40 });
    });
    for (const { p, q, common } of edges) {
      const near = common.some((k) => front[k]);
      view.line(seen(p), seen(q), near ? mix(colors.stage, colors.ink, 0.75) : colors.muted, near ? 1.8 : 1.2, { dash: near ? [] : [4, 5], lift: near ? 21 : -20 });
    }
    const cut = level(now.corner);
    if (cut.length > 2) view.polygon(around(cut.map(seen)).points, { fill: fade(colors.s2, 0.32), stroke: colors.s2, width: 2, lift: 10 });
    const way = states.slice(0, steps.step + 1).map(({ place }) => seen(place));
    for (let i = 1; i < way.length; i++) view.line(way[i - 1], way[i], colors.s3, 5, { lift: 30 });
    way.slice(0, -1).forEach((p) => view.dot(p, 5, colors.s3, { lift: 31 }));
    places.map(seen).forEach((p) => view.dot(p, 3, colors.ink, { ring: false, lift: 25 }));
    const next = states[steps.step + 1];
    const here = way.at(-1);
    if (next) view.arrow(here, sub(seen(next.place), here), fade(colors.s3, 0.75), 3.5, 32);
    view.dot(here, 9, colors.s3, { lift: 40 });
    drawAxes();
    view.flush();
  }

  function drawAxes() {
    const zero = seen([0, 0, 0]);
    axisEnds().forEach((end, i) => {
      view.line(zero, end, colors.muted, 1.4, { lift: -50 });
      const [a, b] = [view.project(zero), view.project(end)];
      const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
      const long = Math.max(1, Math.hypot(dx, dy));
      const away = 10 + (3.4 * program.names[i].length * Math.abs(dx)) / long;
      view.text(end, program.names[i], { dx: (away * dx) / long, dy: (14 * dy) / long + 5, align: "center", color: colors.muted });
    });
  }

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
