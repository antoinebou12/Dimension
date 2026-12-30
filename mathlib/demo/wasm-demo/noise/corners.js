// One value of Perlin noise, step by step: four arrows, four tilted planes, and three blends.

import { View, colors, diverging, draggable, fade, rgb } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { Pixels } from "../../demos/js/pixels.js";
import { caption, controls, h, legend, player, stage } from "../../demos/js/ui.js";
import { COLUMNS, Field, ROWS, signed } from "./field.js";

const CORNERS = [[0, 0], [1, 0], [0, 1], [1, 1]];
const NAMES = ["Lower left", "Lower right", "Upper left", "Upper right"];
/** Length of an arrow in the picture. All of them have the length 1. */
const LONG = 0.4;
/** With this, one unit of noise is almost as high as a square is wide. */
const STEEP = 0.52;
/** The strongest colors are for this value. */
const STRONG = 0.55;
const ALL = 8;
const TILES = 14;
const START = { corner: [50, 35], point: [51.36, 36.3] };
const percent = (v) => `${Math.round(100 * v)}%`;

export function mount(root, lib) {
  const perlin = { now: new lib.WasmPerlin(), version: 0, turned: new Set() };
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Field(left, "A grid with an arrow at each corner and a green point. The point and the tips of the arrows can be moved. On the map, the arrow keys move the point.", { steep: STEEP, fine: 22, pitch: 0.86, keys: true });
  legend(left, [["s3", "The point"], ["high", "Above 0"], ["low", "Below 0"], ["s2", "Arrow that you turned"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 2.6, onChange: (step) => {
    grown = step === ALL ? 0 : 1;
    change();
  } });

  const rows = [...NAMES, "Lower two", "Upper two", "Both"].map((name, k) => {
    const [middle, value] = [h("td"), h("td")];
    const row = h("tr", {}, h("th", { scope: "row" }, name), middle, value);
    if (k < 4) middle.append(h("i", { class: "turning" }, "→"), " · ", h("span"));
    return { row, middle, value };
  });
  side.append(h("h3", {}, "The numbers at the point"), h("table", { class: "noise-table" },
    h("thead", {}, h("tr", {}, ...["Corner", "Arrow · way", "Height"].map((name) => h("th", { scope: "col" }, name)))),
    h("tbody", {}, ...rows.map(({ row }) => row))));
  side.append(h("h3", {}, "How much the far side counts"));
  const curve = new View(stage(side, "The curve of the blend. It starts and ends flat.", "fade-stage"), { flat: true });

  const row = controls(root);
  row.button("Another place", () => {
    const [dx, dy] = [7, 4];
    view.go([view.corner[0] + dx, view.corner[1] + dy]);
    point = [point[0] + dx, point[1] + dy];
    change();
  });
  row.button("Turn all arrows back", () => {
    perlin.now.free();
    Object.assign(perlin, { now: new lib.WasmPerlin(), version: perlin.version + 1, turned: new Set() });
    change();
  });

  let { point } = START;
  /** How far the hills have grown, from 0 to 1. */
  let grown = 1;

  function read([x, y]) {
    const [i, j, a, b, ...rest] = perlin.now.steps(x, y);
    return { cell: [i, j], place: [a, b], products: rest.slice(0, 4), blend: rest.slice(4, 6), sides: rest.slice(6, 8), value: rest[8] };
  }
  /** What a step shows over the whole square. */
  const layer = ({ products, sides, value }, step) => [...products, ...sides, value][step - 1];

  function change() {
    point = view.inside(point);
    view.dirty = true;
    const { cell: [i, j], place, products, blend: [u, v], sides, value } = read(point);
    const step = steps?.step ?? 0;
    CORNERS.forEach(([a, b], k) => {
      const [x, y] = perlin.now.arrow(i + a, j + b);
      const [arrow, , way] = rows[k].middle.childNodes;
      arrow.style.transform = `rotate(${-Math.atan2(y, x)}rad)`;
      arrow.classList.toggle("turned", perlin.turned.has(`${i + a},${j + b}`));
      way.textContent = `(${signed(place[0] - a)}, ${signed(place[1] - b)})`;
    });
    rows[4].middle.textContent = rows[5].middle.textContent = `${percent(1 - u)} left, ${percent(u)} right`;
    rows[6].middle.textContent = `${percent(1 - v)} lower, ${percent(v)} upper`;
    [...products, ...sides, value].forEach((number, k) => {
      const { row, value: cell } = rows[k];
      cell.textContent = signed(number);
      row.toggleAttribute("aria-current", step === k + 1 || (step === ALL && k === 6));
      row.classList.toggle("later", step < k + 1);
    });
    explain(step, { place, products, blend: [u, v], sides, value });
  }

  function explain(step, { place, products, blend: [u, v], sides, value }) {
    const side = (number) => (number < 0 ? "The point lies behind the arrow, so the number is negative." : "The point lies in front of the arrow, so the number is positive.");
    say([
      "A grid with an arrow at each corner. They point in random directions. How high is the ground at the green point? Drag it anywhere.",
      `Each arrow says: at my corner the ground is at 0, and it rises in my direction. For the lower left corner alone, the ground would be this tilted plane. At the point, it is at ${signed(products[0])}.`,
      `The lower right corner has a plane of its own, at ${signed(products[1])}. ${side(products[1])}`,
      `The upper left corner: ${signed(products[2])}. ${side(products[2])}`,
      `The upper right corner: ${signed(products[3])}. Now there are four answers for one point, and each is best close to its own corner.`,
      `So blend them. First the two lower planes: the point is ${percent(place[0])} of the way to the right. The curve turns this into ${percent(u)} for the right plane. The rest is for the left one.`,
      `The two upper planes in the same way, with the same shares: ${signed(sides[1])}.`,
      `Then blend both results from the bottom to the top, with ${percent(v)} for the upper one. That is the noise at the point: ${signed(value)}.`,
      `The same for every point, and there is the landscape. At each corner it is at 0 and rises along the arrow. Drag the tip of an arrow: only the four squares around it change.`,
    ][step]);
  }

  const palette = () => Uint8Array.from(Array.from({ length: 256 }, (_, i) => rgb(diverging((i / 255 - 0.5) / STEEP / STRONG))).flat());

  /** The plane or the blend of a step over the square, colored by its height. */
  function drawLayer(step, [i, j], table) {
    // The upper and the right side belong to the next square.
    const over = (a, b) => layer(read([i + Math.min(a, 0.99999), j + Math.min(b, 0.99999)]), step);
    if (view.flat) {
      const pixels = new Pixels(TILES, TILES).paint((k) => view.colorOf(table, over(((k % TILES) + 0.5) / TILES, 1 - (Math.floor(k / TILES) + 0.5) / TILES)));
      const [[x0, y1], [x1, y0]] = [view.project([i, j, 0]), view.project([i + 1, j + 1, 0])];
      view.push(1, (c) => pixels.draw(c, x0, y0, x1 - x0, y1 - y0, { smooth: true }));
      return;
    }
    const at = (a, b) => view.project(view.at(i + a / TILES, j + b / TILES, over(a / TILES, b / TILES)));
    const seen = Array.from({ length: (TILES + 1) ** 2 }, (_, k) => at(k % (TILES + 1), Math.floor(k / (TILES + 1))));
    const tiles = [];
    for (let k = 0; k < seen.length - TILES - 1; k++) {
      if (k % (TILES + 1) === TILES) continue;
      const corners = [k, k + 1, k + TILES + 2, k + TILES + 1].map((q) => seen[q]);
      const [a, b] = [(k % (TILES + 1)) + 0.5, Math.floor(k / (TILES + 1)) + 0.5].map((v) => v / TILES);
      tiles.push({ corners, depth: corners.reduce((sum, p) => sum + p[2], 0), color: `rgb(${view.colorOf(table, over(a, b)).join()})` });
    }
    tiles.sort((a, b) => a.depth - b.depth);
    view.push(3, (c) => {
      c.globalAlpha = 0.88;
      for (const { corners, color } of tiles) {
        c.beginPath();
        corners.forEach(([x, y]) => c.lineTo(x, y));
        c.closePath();
        c.fillStyle = c.strokeStyle = color;
        c.fill();
        c.lineWidth = 0.6;
        c.stroke();
      }
      c.globalAlpha = 1;
    });
    const rim = [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]].map(([a, b]) => view.at(i + a, j + b, over(a, b)));
    for (let k = 0; k < 4; k++) view.straight(rim[k], rim[k + 1], fade(colors.ink, 0.35), 1, { lift: 4 });
  }

  function drawArrows([i, j], step) {
    for (const [a, b] of view.corners) {
      const [x, y] = perlin.now.arrow(a, b);
      const four = a - i >= 0 && a - i < 2 && b - j >= 0 && b - j < 2;
      const own = step >= 1 && step <= 4 && a - i === CORNERS[step - 1][0] && b - j === CORNERS[step - 1][1];
      const used = step === 0 || step === ALL || own || (four && step > 4);
      const color = perlin.turned.has(`${a},${b}`) ? colors.s2 : colors.ink;
      const tip = view.at(a + LONG * x, b + LONG * y, LONG);
      view.dim(tip, () => {
        view.dart(view.at(a, b, 0), tip, used ? color : fade(color, 0.3), own ? 4 : 2.6, 8);
        view.dot(view.at(a, b, 0), own ? 5 : 3.5, used ? color : colors.muted, { lift: 7 });
      });
    }
  }

  function draw() {
    const { step } = steps;
    const now = read(point);
    const { cell: [i, j] } = now;
    const table = palette();
    view.clear();
    if (step === ALL) view.hills(perlin.version, (...picture) => perlin.now.picture(...picture), table, grown);
    else view.plate();
    if (step < ALL && view.solid) view.polygon([[0, 0], [COLUMNS, 0], [COLUMNS, ROWS], [0, ROWS]].map(([a, b]) => [view.corner[0] + a, view.corner[1] + b, 0]), { fill: fade(colors.muted, 0.12), lift: -20 });
    view.grid(step === ALL ? fade(colors.ink, 0.16) : colors.line, 1.2);
    if (step > 0 && step < ALL) drawLayer(step, [i, j], table);
    const square = [[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]].map(([a, b]) => [i + a, j + b, 0]);
    for (let k = 0; k < 4; k++) view.line(square[k], square[k + 1], fade(colors.ink, step === ALL ? 0.45 : 0.8), 2, { lift: 2 });
    drawArrows([i, j], step);

    const height = step === 0 ? 0 : step === ALL ? grown * now.value : layer(now, step);
    const at = view.at(...point, height);
    const foot = view.at(...point, 0);
    const used = step > 4 ? [] : step ? [CORNERS[step - 1]] : [];
    for (const [a, b] of used) view.straight(view.at(i + a, j + b, 0), foot, colors.ink, 2, { dash: [5, 4], lift: 9 });
    if (view.solid && step) {
      view.straight(foot, at, colors.s3, 3, { lift: 9 });
      view.dot(foot, 3.5, colors.s3, { lift: 9 });
    }
    view.dot(at, 8, colors.s3, { lift: 10 });
    if (step) view.text(at, signed(height), { dx: 13, dy: -9 });
    view.flush();
    drawCurve(now, step);
  }

  function drawCurve({ place: [a, b], blend: [u, v] }, step) {
    curve.clear();
    const plot = new Plot(curve, { x: [0, 1], y: [0, 1], box: [44, 14, -16, -36] });
    plot.axes({ x: "Way through the square", xs: [0, 0.5, 1], ys: [0, 0.5, 1], formatX: percent, formatY: percent });
    plot.line([[0, 0], [1, 1]], colors.line, 1.5, [4, 5]);
    plot.line(Array.from({ length: 61 }, (_, i) => [i / 60, lib.perlinFade(i / 60)]), colors.s1, 3);
    const marks = [[a, u, "x", step === 5 || step === 6], [b, v, "y", step === 7]];
    for (const [t, s, name, strong] of marks) {
      plot.stroke([[plot.px(t), plot.bottom], [plot.px(t), plot.py(s)], [plot.left, plot.py(s)]], fade(colors.s3, strong ? 1 : 0.4), 1.5, [4, 4]);
      plot.dot([t, s], strong ? 7 : 5, colors.s3);
    }
    // The names stay apart when both dots are close together.
    const near = Math.abs(plot.px(a) - plot.px(b)) < 18 && Math.abs(plot.py(u) - plot.py(v)) < 18;
    for (const [t, s, name] of marks) {
      const up = near ? name === "x" : t < 0.5;
      plot.label(plot.px(t) + (up ? -10 : 10), plot.py(s) + (up ? -8 : 16), name, { align: up ? "right" : "left" });
    }
    curve.dirty = false;
  }

  draggable(view, () => {
    const tips = view.corners.map(([a, b]) => {
      const [x, y] = perlin.now.arrow(a, b);
      const at = view.at(a + LONG * x, b + LONG * y, LONG);
      return { at, reach: 20, move: ([p, q]) => {
        const long = Math.hypot(p - a, q - b);
        if (long < 0.08) return;
        perlin.now.turn(a, b, (p - a) / long, (q - b) / long);
        perlin.turned.add(`${a},${b}`);
        perlin.version++;
        change();
      } };
    });
    const { step } = steps;
    const now = read(point);
    const height = step === 0 ? 0 : step === ALL ? now.value : layer(now, step);
    return [...tips, { at: view.at(...point, height), reach: 34, move: (to) => {
      point = to.slice(0, 2);
      change();
    } }];
  });
  view.canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-0.05, 0], ArrowRight: [0.05, 0], ArrowUp: [0, 0.05], ArrowDown: [0, -0.05] }[e.key];
    if (!by || view.solid) return;
    e.preventDefault();
    point = point.map((v, i) => v + by[i]);
    change();
  });

  view.go(START.corner);
  steps.setMax(ALL);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (steps.step === ALL && grown < 1) {
        grown = Math.min(1, grown + dt / 0.9);
        view.dirty = true;
      }
      if (view.dirty || curve.dirty) draw();
      view.dirty = false;
    },
  };
}
