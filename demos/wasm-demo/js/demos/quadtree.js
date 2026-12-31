// A quadtree: add points and watch the cells split, then look for points and count the tests.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, player, readouts, stage } from "../ui.js";
import { icon, iconButton } from "../icons.js";
import { clamp } from "../math.js";

const [SKIP, ENTER, TAKE, TEST, SPLIT] = [0, 1, 2, 3, 4];
const STATE = {
  [SKIP]: { color: "s2", text: () => "The search does not touch this cell. All points inside are left out with one test." },
  [ENTER]: { color: "s1", text: (own) => (own ? `The search touches this cell, so its ${own > 1 ? `${own} points are` : "point is"} tested${own > 1 ? " one by one" : ""}.` : "The search touches this cell, so it looks at its four parts next.") },
  [TAKE]: { color: "s3", text: (own, total) => `This cell lies completely inside of the box. All ${total} points in it are found, without testing them.` },
};
const TOOLS = { add: ["add", "Add points"], box: ["box", "Search in a box"], nearest: ["target", "Nearest point"] };

function random(seed) {
  let s = seed;
  return () => ((s = (s * 16807) % 2147483647), s / 2147483647);
}

/** Ways to place points in the square. */
const PLACES = {
  groups: (next) => {
    const middle = Array.from({ length: 4 }, () => [0.12 + 0.76 * next(), 0.12 + 0.76 * next()]);
    return () => {
      const [x, y] = middle[Math.floor(4 * next())];
      const spread = () => 0.13 * (next() + next() + next() - 1.5);
      return next() < 0.15 ? [next(), next()] : [x + spread(), y + spread()];
    };
  },
  even: (next) => () => [next(), next()],
  ring: (next) => () => {
    const angle = 2 * Math.PI * next();
    return [0.5 + 0.38 * Math.cos(angle), 0.5 + 0.38 * Math.sin(angle)];
  },
};

export function mount(root, { QuadtreeLab }) {
  const face = ([name, words]) => h("span", { class: "with-icon" }, icon(name), words);
  const tool = choice(root, "Tool", Object.entries(TOOLS).map(([id, look]) => [id, face(look)]), "box", () => ask(true));
  const split = h("div", { class: "main-side even" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const canvas = stage(left, "A square with points and the cells of the tree. Drag the box, or tap to add points", "square paint");
  right.append(h("h3", {}, "The same cells as a tree"));
  const treeCanvas = stage(right, "The tree with the whole square on top and the smallest cells below", "low");
  legend(right, [["s2", "Left out"], ["s1", "Touched, look inside"], ["s3", "Inside of the box, or found"]]);
  const numbers = readouts(right, { tests: "Points tested", all: "Without a tree", found: "Found", cells: "Cells", depth: "Levels" });
  const steps = player(root, { label: "Cell", interval: 0.4, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const place = bar.select("Points", [["groups", "In groups"], ["even", "Everywhere"], ["ring", "On a circle"]], "groups", () => fill());
  const count = bar.slider("Number", { min: 0, max: 600, step: 20, value: 160 }, () => fill());
  const capacity = bar.slider("Points in a cell", { min: 1, max: 16, value: 4 }, () => rules());
  const deepest = bar.slider("Most splits", { min: 0, max: 9, value: 7 }, () => rules());
  iconButton(bar, "trash", "Remove all points", () => {
    count.value = 0;
    fill();
    tool.value = "add";
    ask();
  });

  const view = new View(canvas, { flat: true, target: [0.5, 0.5, 0], fit: [0.53, 0.53] });
  const chart = new View(treeCanvas, { flat: true });
  const lab = new QuadtreeLab(capacity.value, deepest.value);
  const target = { box: [0.36, 0.55, 0], nearest: [0.55, 0.4, 0] };
  const HALF = [0.17, 0.12];
  let dirty = true;
  let points, cells, byNumber, trace, found, tested, last;

  function fill() {
    const next = random(5);
    const make = PLACES[place.value](next);
    lab.clear();
    lab.setRules(capacity.value, deepest.value);
    for (let i = 0; i < count.value; i++) lab.add(...make());
    last = null;
    read();
    ask(true);
  }

  function rules() {
    lab.setRules(capacity.value, deepest.value);
    last = null;
    read();
    ask();
  }

  function read() {
    const flat = lab.points();
    points = Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1], 0]);
    const all = lab.cells();
    cells = Array.from({ length: all.length / 9 }, (_, i) => {
      const [number, x0, y0, x1, y1, depth, own, total, wasSplit] = all.subarray(9 * i, 9 * i + 9);
      return { number, area: [x0, y0, x1, y1], depth, own, total, split: wasSplit === 1 };
    });
    byNumber = new Map(cells.map((cell) => [cell.number, cell]));
    // A cell is as wide in the tree as the points inside of it, and empty ones are only thin.
    const place = (cell, from, to) => {
      cell.span = [from, to];
      if (!cell.split) return;
      const at = cells.indexOf(cell) + 1;
      const parts = cells.slice(at).filter((c) => c.depth === cell.depth + 1).slice(0, 4);
      const weight = (c) => c.total + 0.4;
      const whole = parts.reduce((sum, c) => sum + weight(c), 0);
      let start = from;
      for (const part of parts) {
        const end = start + ((to - from) * weight(part)) / whole;
        place(part, start, end);
        start = end;
      }
    };
    place(cells[0], 0, 1);
    dirty = true;
  }

  const box = () => {
    const [x, y] = target.box;
    return [x - HALF[0], y - HALF[1], x + HALF[0], y + HALF[1]];
  };

  /** Runs the search again. `play` shows it from the start. */
  function ask(play = false) {
    trace = [];
    found = new Set();
    tested = [];
    if (tool.value !== "add" && points.length) {
      let flat;
      if (tool.value === "box") {
        flat = lab.traceFind(...box());
        found = new Set(lab.find(...box()));
      } else {
        const all = lab.traceNearest(target.nearest[0], target.nearest[1]);
        found = new Set([all[0]]);
        flat = all.subarray(1);
      }
      for (let i = 0; i < flat.length; i += 2) {
        if (flat[i] === TEST) tested.push([flat[i + 1], trace.length]);
        else trace.push([flat[i], flat[i + 1]]);
      }
    }
    const player = steps;
    root.querySelector(".player").hidden = tool.value === "add";
    if (play) player.restart();
    player.setMax(trace.length, trace.length);
    dirty = true;
  }

  // Adding: a tap makes one point, and a drag makes a line of them.
  let drawing = null;
  const inside = ([x, y]) => x >= 0 && y >= 0 && x <= 1 && y <= 1;
  function add(event) {
    const [x, y] = view.unproject(event);
    if (!inside([x, y]) || points.length >= 2000) return;
    if (drawing?.at && Math.hypot(x - drawing.at[0], y - drawing.at[1]) < 0.012) return;
    drawing = { at: [x, y] };
    const flat = lab.add(x, y);
    last = { cells: [], splits: [], age: 0 };
    for (let i = 0; i < flat.length; i += 2) (flat[i] === SPLIT ? last.splits : last.cells).push(flat[i + 1]);
    read();
    ask();
  }
  canvas.addEventListener("pointerdown", (e) => {
    if (tool.value !== "add") return;
    canvas.setPointerCapture(e.pointerId);
    drawing = {};
    add(e);
  });
  canvas.addEventListener("pointermove", (e) => drawing && add(e));
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (drawing = null));

  draggable(view, () => {
    if (tool.value === "add") return [];
    const at = target[tool.value];
    const move = ([x, y]) => {
      at[0] = clamp(x, 0, 1);
      at[1] = clamp(y, 0, 1);
      ask();
    };
    return [{ at, reach: 400, move }];
  });

  function draw() {
    const now = tool.value === "add" ? null : steps.step;
    const seen = new Map(trace.slice(0, now ?? 0).map(([what, cell]) => [cell, what]));
    const current = now ? trace[now - 1][1] : -1;
    const px = (x) => view.project([x, 0, 0])[0];
    const py = (y) => view.project([0, y, 0])[1];
    const { context: c } = view;
    view.clear();
    const rect = ([x0, y0, x1, y1]) => [px(x0), py(y1), px(x1) - px(x0), py(y0) - py(y1)];

    c.fillStyle = mix(colors.stage, colors.shape, 0.12);
    c.fillRect(...rect([0, 0, 1, 1]));
    const leaves = cells.filter((cell) => !cell.split);
    for (const [number, what] of seen) {
      const cell = byNumber.get(number);
      if (cell.split && what === ENTER) continue;
      c.fillStyle = fade(colors[STATE[what].color], what === ENTER ? 0.2 : 0.26);
      c.fillRect(...rect(cell.area));
    }
    c.lineWidth = 1;
    c.strokeStyle = mix(colors.stage, colors.ink, 0.3);
    for (const cell of leaves) c.strokeRect(...rect(cell.area));
    if (current >= 0) {
      c.lineWidth = 3;
      c.strokeStyle = colors[STATE[trace[now - 1][0]].color];
      c.strokeRect(...rect(byNumber.get(current).area));
    }
    if (last && tool.value === "add") {
      const strong = Math.max(0, 1 - last.age / 1.6);
      last.cells.forEach((number, i) => {
        if (last.age < 0.09 * i || !strong) return;
        c.strokeStyle = fade(colors.s1, strong);
        c.lineWidth = 3;
        c.strokeRect(...rect(byNumber.get(number).area));
      });
      for (const number of last.splits) {
        c.fillStyle = fade(colors.s3, 0.35 * strong);
        c.fillRect(...rect(byNumber.get(number).area));
      }
    }

    const asked = new Set(tested.filter(([, at]) => now != null && at <= now).map(([i]) => i));
    const all = now === trace.length;
    const taken = [...seen].filter(([, what]) => what === TAKE).map(([number]) => byNumber.get(number).area);
    const within = ([x, y], [x0, y0, x1, y1]) => x >= x0 && x <= x1 && y >= y0 && y <= y1;
    const size = clamp(9 - points.length / 90, 3.2, 6);
    points.forEach((p, i) => {
      const hit = found.has(i) && (tool.value === "nearest" ? all : asked.has(i) || taken.some((area) => within(p, area)));
      c.beginPath();
      c.arc(px(p[0]), py(p[1]), hit ? size + 1.5 : size, 0, 7);
      c.fillStyle = hit ? colors.s3 : asked.has(i) ? colors.s1 : mix(colors.stage, colors.ink, 0.62);
      c.fill();
      if (hit) {
        c.lineWidth = 2;
        c.strokeStyle = colors.stage;
        c.stroke();
      }
    });

    if (tool.value === "box") {
      c.lineWidth = 3;
      c.strokeStyle = colors.ink;
      c.strokeRect(...rect(box()));
    } else if (tool.value === "nearest") {
      const [x, y] = target.nearest;
      if (found.size) {
        const [to] = [...found].map((i) => points[i]);
        c.beginPath();
        c.arc(px(x), py(y), Math.hypot(to[0] - x, to[1] - y) * view.scale, 0, 7);
        c.setLineDash([6, 5]);
        c.lineWidth = 2;
        c.strokeStyle = colors.s3;
        c.stroke();
        c.setLineDash([]);
      }
      view.dot(target.nearest, 9, colors.ink);
      view.text(target.nearest, "drag me", { dx: 14, dy: 5 });
    }
    view.flush();
    drawTree(seen, current);

    const levels = Math.max(...cells.map((cell) => cell.depth));
    numbers.set({
      tests: tool.value === "add" ? "–" : asked.size,
      all: tool.value === "add" ? "–" : points.length,
      found: tool.value === "add" ? "–" : tool.value === "nearest" ? (all && found.size ? 1 : 0) : points.filter((p, i) => found.has(i) && (asked.has(i) || taken.some((area) => within(p, area)))).length,
      cells: leaves.length,
      depth: levels + 1,
    });
    explain(now);
  }

  function drawTree(seen, current) {
    const { context: c, width, height } = chart;
    chart.clear();
    const rows = Math.max(...cells.map((cell) => cell.depth), 3) + 1;
    const step = height / rows;
    const passed = tool.value === "add" && last ? new Set(last.cells) : null;
    for (const cell of cells) {
      const [from, to] = cell.span;
      const what = seen.get(cell.number);
      const color = what != null ? colors[STATE[what].color] : passed?.has(cell.number) ? colors.s1 : cell.total ? colors.shape : mix(colors.stage, colors.shape, 0.4);
      const wide = (to - from) * width;
      c.fillStyle = color;
      c.globalAlpha = cell.number === current || what == null ? 1 : 0.65;
      c.fillRect(from * width + 0.5, cell.depth * step + 0.5, Math.max(0.6, wide - 1), step - 1.5);
      c.globalAlpha = 1;
      if (cell.number === current) {
        c.lineWidth = 2;
        c.strokeStyle = colors.ink;
        c.strokeRect(from * width + 1, cell.depth * step + 1, Math.max(2, wide - 2), step - 2.5);
      }
      if (wide > 22 && step > 13) {
        c.font = "600 12px system-ui, sans-serif";
        c.textAlign = "center";
        c.fillStyle = what != null || passed?.has(cell.number) ? "#ffffff" : colors.ink;
        c.fillText(String(cell.total), ((from + to) / 2) * width, (cell.depth + 0.5) * step + 4);
      }
    }
  }

  function explain(now) {
    if (tool.value === "add") {
      if (!last) return say("Tap to add a point, or drag to draw many. A cell that gets too full splits into four.");
      const parts = last.splits.length;
      return say(parts
        ? `This cell got its ${capacity.value + 1}${ending(capacity.value + 1)} point, so it split into four${parts > 1 ? `, ${parts} times in a row, because the points are close together` : ""}.`
        : `The point went down ${last.cells.length - 1} level${last.cells.length === 2 ? "" : "s"}. In each cell, it only asks: left or right, and up or down?`);
    }
    if (!points.length) return say("There are no points yet. Pick “Add points”.");
    if (!now) return say("Nothing tested yet. The search starts with the whole square.");
    const [what, number] = trace[now - 1];
    const cell = byNumber.get(number);
    if (tool.value === "nearest" && now === trace.length)
      return say(`Found after ${tested.length} of ${points.length} points. Cells outside of the dashed circle cannot have a closer one.`);
    if (tool.value === "nearest" && what === SKIP) return say("This cell is farther away than the best point so far, so nobody has to look inside.");
    say(STATE[what].text(cell.own, cell.total));
  }

  const ending = (n) => (n % 10 === 2 && n !== 12 ? "nd" : n % 10 === 3 && n !== 13 ? "rd" : "th");

  fill();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (tool.value !== "add") steps.tick(dt);
      if (last && last.age < 1.7) {
        last.age += dt;
        dirty = true;
      }
      if (dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
