// The Poisson idea in the plane: points on a curve, their normals, and the function that fits them.

import { View, colors, fade } from "../view.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { Pixels } from "../pixels.js";
import { draggableByTouch, mover } from "../mover.js";
import { clamp } from "../math.js";
import { caption, choice, controls, legend, player, readouts, stage } from "../ui.js";
import { split } from "../mesh.js";
import { insideTable } from "../scan.js";

const STEPS = [["points", "Points"], ["normals", "Normals"], ["wishes", "Wishes"], ["function", "Function"], ["curve", "Curve"]];
/** The grid: the side of a cell, and how many there are across and up. It covers the whole picture. */
const GRID = [0.0815, 80, 40];
/** So many normals next to each other are turned around. */
const TURNED = 5;
/** The picture on top, and below it the height of the function along a line. */
const WIDE = 2.55;
const TOP = 1.62;
const [FLOOR, ROOF] = [-2.62, -1.92];
/** Where the points can go. */
const [REACH_X, REACH_Y] = [2.2, 1.25];

/** Points on a closed curve at even distances, with noise and a gap at the right side. */
function curve(count, noise, gap) {
  const fine = 720;
  const at = (i) => {
    const a = (2 * Math.PI * i) / fine;
    const r = 0.95 * (1 + 0.2 * Math.cos(3 * a + 0.6) + 0.12 * Math.cos(2 * a));
    return [1.35 * r * Math.cos(a), r * Math.sin(a)];
  };
  const far = [0];
  for (let i = 1; i <= fine; i++) far.push(far[i - 1] + Math.hypot(...at(i).map((v, k) => v - at(i - 1)[k])));
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 1073741823.5 - 1;
  const out = [];
  for (let k = 0; k < count; k++) {
    const share = gap / 2 + ((1 - gap) * (k + 0.5)) / count;
    const i = far.findIndex((d) => d >= share * far[fine]);
    // The sum of two even random numbers is more often small than large.
    out.push(at(i).map((v) => v + 0.7 * noise * (random() + random())));
  }
  return out;
}

export function mount(root, { CurveCloud }) {
  const which = choice(root, "Step", STEPS, "points", (id) => steps.go(STEPS.findIndex(([name]) => name === id)));
  const { left, right } = split(root);
  const view = new View(stage(left, "Points on a curve with their normals, and a function that is 1 inside and 0 outside", "tall"),
    { flat: true, target: [0, (TOP + FLOOR - 0.16) / 2, 0], fit: [WIDE, (TOP - FLOOR + 0.16) / 2] });
  legend(left, [["ink", "Points"], ["s2", "Chosen point"], ["s3", "Curve"], ["low", "Inside"], ["high", "Outside"]]);
  const steps = player(left, { label: "Step", interval: 1, onChange: (i) => enter(STEPS[i][0]) });
  const say = caption(left);
  const bar = controls(right);
  const amount = bar.slider("Points", { min: 12, max: 80, step: 2, value: 40 }, () => fresh());
  const noise = bar.slider("Noise", { min: 0, max: 0.1, step: 0.01, value: 0, format: (v) => v.toFixed(2) }, () => fresh());
  const gap = bar.slider("Missing part", { min: 0, max: 40, step: 2, value: 0, format: (v) => `${v} %` }, () => fresh());
  bar.button(`Turn ${TURNED} normals around`, () => {
    const turn = !flipped.has(chosen);
    for (let k = 0; k < TURNED; k++) {
      const i = (chosen + k - (TURNED >> 1) + points.length) % points.length;
      turn ? flipped.add(i) : flipped.delete(i);
    }
    if (step === "points") steps.go(1);
    compute();
  });
  bar.button("Start again", () => fresh());
  const numbers = readouts(right, { level: "Value on the curve", inside: "Highest value", wrong: "Normals turned around" });
  const panel = mover(right, {
    title: "Move a point with sliders", name: "Point", axes: ["Left to right", "Down to up"], low: -2.2, high: 2.2,
    count: () => points.length,
    get: (i) => points[i],
    move: (i, to) => move(i, to),
    onPick: (i) => ((chosen = i), (view.dirty = true)),
  });

  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let step = "points";
  let part = 0;
  let points = [];
  let flipped = new Set();
  let chosen = 0;
  /** Height of the dashed line. */
  let level = 0.1;
  let now = null;

  draggableByTouch(view, () => [
    ...points.map((p, i) => ({ at: [...p, 0], reach: 18, move: (to) => ((chosen = i), move(i, to)) })),
    { at: [-WIDE + 0.12, level, 0], reach: 24, move: ([, y]) => ((level = clamp(y, -1.2, 1.2)), (view.dirty = true)) },
  ]);

  function fresh() {
    points = curve(amount.value, noise.value, gap.value / 100);
    flipped = new Set();
    chosen = Math.floor(0.3 * points.length);
    compute();
    panel.update(chosen);
  }

  function move(i, [x, y]) {
    points[i] = [clamp(x, -REACH_X, REACH_X), clamp(y, -REACH_Y, REACH_Y)];
    compute();
    panel.update(chosen);
  }

  function compute() {
    now?.cloud.free();
    const cloud = new CurveCloud(new Float32Array(points.flat()), new Uint32Array(flipped), ...GRID);
    now = { cloud, normals: groups(cloud.normals(), 2), cells: cloud.cells, min: cloud.min, cell: cloud.cell, level: cloud.level, values: cloud.values(), line: groups(cloud.line(), 4), wishes: cloud.wishes() };
    numbers.set({ level: now.level.toFixed(2), inside: now.values.reduce((a, b) => Math.max(a, b), 0).toFixed(2), wrong: flipped.size });
    tell();
  }

  function enter(name) {
    step = name;
    part = calm || !["wishes", "function"].includes(name) ? 1 : 0;
    which.value = name;
    if (now) tell();
  }

  function tell() {
    say({
      points: "Points on a curve that we do not know. We want a function that is 1 inside and 0 outside, because then the curve is where it jumps. Drag the points, or go on.",
      normals: "A line through a few neighbors gives the normal of each point, and all of them point out.",
      wishes: "At each point, the function has to rise from 0 to 1 against the normal. So each point puts a wish on the grid around it: rise in this direction. Everywhere else the wish is not to change at all.",
      function: "This function fits all the wishes best. It is a mountain with a flat top and steep sides. Below you see its height along the dashed line, which you can drag.",
      curve: flipped.size
        ? "Normals that point in ask for the opposite. The function falls where it should rise, and the curve leaves the points. This is why all normals must agree first."
        : gap.value
          ? "Nobody asks for anything in the gap, so the function goes from 0 to 1 slowly there. But it still has a middle, and the curve closes."
          : "The curve is where the function has the value in the middle: the mean of its values at the points.",
    }[step]);
    view.dirty = true;
  }

  /** The function as colors, from the ground up while the picture moves. */
  function paint() {
    const [nx, ny] = now.cells.map((n) => n + 1);
    const pixels = new Pixels(nx, ny);
    const palette = insideTable();
    const color = (v) => {
      const t = v < now.level ? (0.5 * v) / now.level : 0.5 + (0.5 * (v - now.level)) / (1 - now.level);
      const slot = 3 * Math.round(255 * clamp(t, 0, 1));
      return [palette[slot], palette[slot + 1], palette[slot + 2]];
    };
    pixels.paint((i) => color(part * now.values[(ny - 1 - Math.floor(i / nx)) * nx + (i % nx)]));
    const { min, cell } = now;
    const [x, y] = view.project([min[0] - cell / 2, min[1] + (ny - 0.5) * cell, 0]);
    const [r, g, b] = color(0);
    const [x0, y0] = view.project([-WIDE, TOP, 0]);
    const [x1, y1] = view.project([WIDE, -TOP + 0.02, 0]);
    view.push(-1e4, (c) => {
      c.save();
      c.beginPath();
      c.rect(0, 0, view.width, y1);
      c.clip();
      c.fillStyle = `rgb(${r}, ${g}, ${b})`;
      c.fillRect(0, Math.min(0, y0), Math.max(view.width, x1 - x0), y1);
      pixels.draw(c, x, y, nx * cell * view.scale, ny * cell * view.scale, { smooth: true });
      c.restore();
    });
  }

  function drawWishes() {
    const [nx] = now.cells.map((n) => n + 1);
    const { wishes, min, cell } = now;
    let most = 0;
    for (let i = 0; i < wishes.length; i += 2) most = Math.max(most, Math.hypot(wishes[i], wishes[i + 1]));
    view.push(5, (c) => {
      c.beginPath();
      for (let i = 0; i < wishes.length / 2; i++) {
        const [a, b] = [wishes[2 * i], wishes[2 * i + 1]];
        const size = Math.hypot(a, b) / most;
        if (size < 0.06) continue;
        const at = [min[0] + (i % nx) * cell, min[1] + Math.floor(i / nx) * cell, 0];
        const long = 1.15 * cell * view.scale * Math.sqrt(size) * part;
        const [x, y] = view.project(at);
        const [u, v] = [a / most / size, -b / most / size];
        const [x1, y1] = [x + (long * u) / 2, y + (long * v) / 2];
        const head = 0.42 * long;
        c.moveTo(x - (long * u) / 2, y - (long * v) / 2);
        c.lineTo(x1, y1);
        c.moveTo(x1 - head * (u - 0.6 * v), y1 - head * (v + 0.6 * u));
        c.lineTo(x1, y1);
        c.lineTo(x1 - head * (u + 0.6 * v), y1 - head * (v - 0.6 * u));
      }
      c.strokeStyle = colors.s1;
      c.lineWidth = 1.3;
      c.lineCap = c.lineJoin = "round";
      c.stroke();
    });
  }

  /** The height of the function along the dashed line, on the same scale from left to right. */
  function drawProfile(known) {
    const [low, high] = [view.project([-WIDE, FLOOR, 0]), view.project([WIDE, ROOF, 0])];
    const border = view.project([0, -TOP + 0.02, 0])[1];
    const label = (text, x, height, align = "left") => view.push(24, (c) => {
      c.font = "600 12px system-ui, sans-serif";
      c.fillStyle = colors["ink-2"];
      c.textAlign = align;
      c.fillText(text, x, height);
      c.textAlign = "left";
    });
    const y = (v) => low[1] + (high[1] - low[1]) * v;
    view.push(-9e3, (c) => {
      c.fillStyle = colors.stage;
      c.fillRect(0, border, view.width, view.height - border);
      c.fillStyle = colors.line;
      c.fillRect(0, border, view.width, 1);
    });
    for (const [v, name] of [[0, "outside 0"], [1, "inside 1"]]) {
      view.push(20, (c) => {
        c.beginPath();
        c.moveTo(0, y(v));
        c.lineTo(view.width, y(v));
        c.strokeStyle = colors.line;
        c.lineWidth = 1;
        c.stroke();
      });
      label(name, 8, y(v) - 5);
    }
    if (!known) {
      label("the height of the function comes in step 3", view.width / 2, y(0.5) + 4, "center");
      return;
    }
    const n = Math.round(view.width / 2);
    const [x0, x1] = [-view.width / 2 / view.scale, view.width / 2 / view.scale];
    const heights = now.cloud.profile(x0, x1, level, n);
    const line = Array.from(heights, (v, i) => [x0 + ((x1 - x0) * i) / (n - 1), FLOOR + (ROOF - FLOOR) * part * v]);
    view.push(21, (c) => {
      c.beginPath();
      c.moveTo(0, y(0));
      for (const [a, b] of line) c.lineTo(...view.project([a, b, 0]).slice(0, 2));
      c.lineTo(view.width, y(0));
      c.fillStyle = fade(colors.low, 0.22);
      c.fill();
    });
    strokePath(view, line, colors.ink, 2, { lift: 22 });
    if (step !== "curve") return;
    view.push(23, (c) => {
      c.beginPath();
      c.moveTo(0, y(now.level));
      c.lineTo(view.width, y(now.level));
      c.setLineDash([2, 4]);
      c.strokeStyle = colors.s3;
      c.lineWidth = 2;
      c.stroke();
      c.setLineDash([]);
    });
  }

  function draw() {
    const at = STEPS.findIndex(([name]) => name === step);
    const [normals, known, done] = [at >= 1, at >= 3, at >= 4];
    view.clear();
    if (known) paint();
    drawProfile(known);
    if (step === "wishes") drawWishes();
    if (known) {
      const across = view.width / 2 / view.scale;
      strokePath(view, [[-across, level], [across, level]], fade(colors.ink, 0.7), 1.5, { lift: 6, dash: [5, 5] });
      view.dot([-WIDE + 0.12, level, 0], 7, colors.ink, { lift: 30 });
    }
    if (done) strokePieces(view, now.line, colors.stage, 7, { lift: 8 });
    if (done) strokePieces(view, now.line, colors.s3, 4, { lift: 9 });
    const radius = view.width < 420 ? 2.8 : 4;
    points.forEach((p, i) => {
      if (normals && step !== "wishes") view.arrow([...p, 0], [...now.normals[i].map((v) => 0.24 * v), 0], flipped.has(i) ? colors.s2 : colors.ink, flipped.has(i) ? 2.4 : 1.6, 12);
      view.dot([...p, 0], i === chosen ? 1.5 * radius : radius, i === chosen ? colors.s2 : colors.ink, { lift: 40 });
    });
    view.flush();
  }

  fresh();
  steps.setMax(STEPS.length - 1);
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(part < 1 ? 0 : 0.3 * dt);
      if (part < 1) {
        part = Math.min(1, part + dt / 1.1);
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
