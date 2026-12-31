// UML diagrams as inline SVG, without a library: activities, states, classes and sequences.
//
// A diagram that is too wide for the page turns top-down, then gets a little smaller, and only then
// scrolls in its own box.
//
//   const diagram = activity(root, {
//     title: "How a question is answered",
//     boxes: [["cut", "Cut into chunks"], ["ok", "Enough?", { kind: "choice" }]],
//     arrows: [["cut", "ok"], ["ok", "cut", "no"]],
//   });
//   diagram.mark("cut"); // lights up the box that is running now

import { h } from "./ui.js";

const SVG = "http://www.w3.org/2000/svg";
const FONT = "system-ui, -apple-system, sans-serif";
const LINE = 17; // height of a line of text
const SMALL = 15; // height of a line of small text
const MARGIN = 14;
const SHRUNK = 0.8; // a diagram gets this much smaller before it scrolls
const HEAD = 9; // length of an arrow head

function s(tag, attributes = {}, ...children) {
  const el = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attributes)) if (value != null) el.setAttribute(name, value);
  el.append(...children);
  return el;
}

const pen = document.createElement("canvas").getContext("2d");
const STYLES = { bold: [13, 600, LINE], plain: [12, 400, SMALL], code: [12, 400, SMALL] };

function measure(text, style) {
  const [size, weight] = STYLES[style];
  pen.font = `${weight} ${size}px ${style === "code" ? 'ui-monospace, "Cascadia Code", Menlo, monospace' : FONT}`;
  return pen.measureText(text).width;
}

function wrap(text, style, most) {
  const lines = [];
  for (const part of String(text).split("\n")) {
    let line = "";
    for (const word of part.split(" ")) {
      const longer = line ? `${line} ${word}` : word;
      if (line && measure(longer, style) > most) {
        lines.push(line);
        line = word;
      } else line = longer;
    }
    lines.push(line);
  }
  return { lines, style, width: Math.ceil(Math.max(...lines.map((l) => measure(l, style)))), height: lines.length * STYLES[style][2] };
}

/** Writes wrapped lines. `x` is their middle, or their left side for `anchor` "start". */
function write({ lines, style }, x, top, anchor = "middle") {
  const step = STYLES[style][2];
  return lines.map((line, i) => s("text", { class: `uml-${style}`, x, y: top + (i + 0.5) * step, dy: "0.35em", "text-anchor": anchor }, line));
}

function route(points) {
  let d = `M${points[0].map(round).join(" ")}`;
  for (let i = 1; i < points.length - 1; i++) {
    const [a, b, c] = [points[i - 1], points[i], points[i + 1]];
    const near = (p) => {
      const far = Math.hypot(p[0] - b[0], p[1] - b[1]);
      const t = Math.min(7, far / 2) / (far || 1);
      return [b[0] + (p[0] - b[0]) * t, b[1] + (p[1] - b[1]) * t].map(round).join(" ");
    };
    d += `L${near(a)}Q${b.map(round).join(" ")} ${near(c)}`;
  }
  return `${d}L${points.at(-1).map(round).join(" ")}`;
}

const round = (v) => Math.round(10 * v) / 10;

/** The end of a line: `open` and `solid` arrows, a `hollow` triangle, or a `diamond`. */
function head(kind, at, from) {
  const length = Math.hypot(at[0] - from[0], at[1] - from[1]) || 1;
  const [ux, uy] = [(at[0] - from[0]) / length, (at[1] - from[1]) / length];
  const corner = (back, side) => `${round(at[0] - back * ux - side * uy)} ${round(at[1] - back * uy + side * ux)}`;
  const tip = corner(0, 0);
  if (kind === "open") return s("path", { class: "uml-head open", d: `M${corner(HEAD, 5)}L${tip}L${corner(HEAD, -5)}` });
  if (kind === "diamond") return s("path", { class: "uml-head", d: `M${tip}L${corner(7, 5)}L${corner(14, 0)}L${corner(7, -5)}Z` });
  if (kind === "hollow") return s("path", { class: "uml-head hollow", d: `M${tip}L${corner(12, 7)}L${corner(12, -7)}Z` });
  return s("path", { class: "uml-head", d: `M${tip}L${corner(HEAD, 4.5)}L${corner(HEAD, -4.5)}Z` });
}

// Boxes in layers, after Sugiyama, Tagawa and Toda (1981): put each box one layer behind the boxes
// before it, sort the layers so that few lines cross, and then move the boxes close to their
// neighbors. `along` is the direction from layer to layer, and `across` runs through one layer.

const NEARLY = 5;
const ROOMY = { layer: 30, label: 15, item: 22, track: 9, lane: 16, inside: 24, margin: MARGIN };
const TIGHT = { layer: 28, label: 13, item: 9, track: 8, lane: 9, inside: 14, margin: 5 };
let gap = ROOMY;

function layering(names, arrows) {
  const state = new Map();
  const visit = (name) => {
    state.set(name, "open");
    for (const arrow of arrows.filter((a) => a.from === name)) {
      arrow.back = state.get(arrow.to) === "open";
      if (!state.has(arrow.to)) visit(arrow.to);
    }
    state.set(name, "done");
  };
  for (const name of names) if (!state.has(name)) visit(name);
  const forward = arrows.filter((arrow) => !arrow.back);
  const layer = new Map(names.map((name) => [name, 0]));
  for (const _ of names) for (const { from, to } of forward) layer.set(to, Math.max(layer.get(to), layer.get(from) + 1));
  // A box that nothing leads to stands right before the first box that needs it.
  for (const name of names) {
    const next = forward.filter((arrow) => arrow.from === name).map((arrow) => layer.get(arrow.to));
    if (next.length && !forward.some((arrow) => arrow.to === name)) layer.set(name, Math.min(...next) - 1);
  }
  return layer;
}

const mean = (list) => list.reduce((sum, v) => sum + v, 0) / list.length;

function crossings(rows) {
  let count = 0;
  for (const row of rows) {
    const lines = row.flatMap((item, i) => item.after.map((next) => [i, next.place]));
    for (let i = 0; i < lines.length; i++)
      for (let j = 0; j < i; j++) if ((lines[i][0] - lines[j][0]) * (lines[i][1] - lines[j][1]) < 0) count += 1;
  }
  return count;
}

/** Sorts each row by the average place of the neighbors, back and forth, and keeps the best order. */
function untangle(rows) {
  const number = (row) => row.forEach((item, i) => (item.place = i));
  rows.forEach(number);
  let [best, least] = [rows.map((row) => [...row]), crossings(rows)];
  for (let turn = 0; turn < 8 && least > 0; turn++) {
    const [side, order] = turn % 2 ? ["after", [...rows].reverse()] : ["before", rows];
    for (const row of order) {
      const wish = new Map(row.map((item) => [item, item[side].length ? mean(item[side].map((o) => o.place)) : item.place]));
      row.sort((a, b) => wish.get(a) - wish.get(b));
      number(row);
    }
    const now = crossings(rows);
    if (now < least) [best, least] = [rows.map((row) => [...row]), now];
  }
  best.forEach((row, i) => rows[i].splice(0, row.length, ...row));
  rows.forEach(number);
}

/** Moves the items of a row close to their neighbors (least squares), but keeps them apart. */
function settle(row) {
  const groups = [];
  let shift = 0;
  row.forEach((item, i) => {
    if (i) shift += (row[i - 1].size[1] + item.size[1]) / 2 + gap.item;
    const near = [...item.before, ...item.after];
    const weight = near.length || 1;
    const wish = near.length ? mean(near.map((o) => o.across)) : item.across;
    let group = { sum: weight * (wish - shift), weight, items: [[item, shift]] };
    // Items that would touch form a group, and the group stands where its items want to be on average.
    while (groups.length && groups.at(-1).sum / groups.at(-1).weight > group.sum / group.weight) {
      const last = groups.pop();
      group = { sum: last.sum + group.sum, weight: last.weight + group.weight, items: [...last.items, ...group.items] };
    }
    groups.push(group);
  });
  for (const { sum, weight, items } of groups) for (const [item, offset] of items) item.across = sum / weight + offset;
}

/** Where a line leaves a box: in the middle, or for a bar right across from the other end. */
const port = (item, other) => {
  if (!item.bar) return item.across;
  const half = item.size[1] / 2 - 8;
  return Math.max(item.across - half, Math.min(item.across + half, other.across));
};

/** Gives each sideways part of a line its own track, unless both have the same start or end. */
function tracks(jogs) {
  const lines = [];
  for (const jog of jogs) {
    const [low, high] = [Math.min(jog.from, jog.to), Math.max(jog.from, jog.to)];
    const free = (line) => line.every((o) => o.a === jog.a || o.b === jog.b || high + 6 < o.low || o.high + 6 < low);
    let i = lines.findIndex(free);
    if (i < 0) i = lines.push([]) - 1;
    lines[i].push({ ...jog, low, high });
    jog.track = i;
  }
  return lines.length;
}

/**
 * Finds a place for boxes `{ name, size: [along, across] }` and arrows `{ from, to, size }`, where the
 * size is the one of the label. Adds `along` and `across` to the boxes, and `points` and `label` to
 * the arrows.
 */
function arrange(boxes, arrows) {
  const layer = layering(boxes.map((box) => box.name), arrows);
  const byName = new Map(boxes.map((box) => [box.name, Object.assign(box, { before: [], after: [], real: true })]));
  // Labels stand in a row of their own between two layers, so that they never touch a box.
  const last = Math.max(...layer.values());
  const all = Array.from({ length: 2 * last + 1 }, () => []);
  for (const box of boxes) all[2 * layer.get(box.name)].push(box);
  const labeled = new Set(arrows.filter((a) => !a.back && a.size).map((a) => 2 * layer.get(a.from) + 1));
  for (const arrow of arrows) {
    if (arrow.back) continue;
    arrow.items = [byName.get(arrow.from)];
    for (let r = 2 * layer.get(arrow.from) + 1; r < 2 * layer.get(arrow.to); r++) {
      if (r % 2 && !labeled.has(r)) continue;
      const holds = arrow.size && arrow.items.length === 1;
      const item = { size: holds ? arrow.size : [0, 0], holds, before: [], after: [] };
      all[r].push(item);
      arrow.items.push(item);
    }
    arrow.items.push(byName.get(arrow.to));
    arrow.items.forEach((item, i, list) => {
      if (!i) return;
      item.before.push(list[i - 1]);
      list[i - 1].after.push(item);
    });
  }
  const rows = all.filter((_, r) => r % 2 === 0 || labeled.has(r));
  untangle(rows);
  for (const item of rows.flat()) item.across = 0;
  for (let turn = 0; turn < 300; turn++) for (const row of turn % 2 ? [...rows].reverse() : rows) settle(row);
  for (const bar of boxes.filter((box) => box.bar)) {
    const near = [...bar.before, ...bar.after].map((o) => o.across);
    const [low, high] = [Math.min(...near), Math.max(...near)];
    bar.across = (low + high) / 2;
    bar.size[1] = high - low + 28;
  }

  let along = 0;
  rows.forEach((row, r) => {
    const thick = Math.max(...row.map((item) => item.size[0]));
    for (const item of row) item.along = along + thick / 2;
    along += thick;
    if (r === rows.length - 1) return;
    const jogs = row.flatMap((a) => a.after.map((b) => ({ a, b, from: port(a, b), to: port(b, a) }))).filter(({ from, to }) => Math.abs(from - to) > NEARLY);
    const count = tracks(jogs);
    const real = rows[r + 1].some((item) => item.real);
    const wide = (real && row.some((item) => item.real) ? gap.layer : gap.label + (real ? 8 : 0)) + gap.track * Math.max(0, count - 1);
    const end = wide - (real ? HEAD + 3 : 3);
    for (const { a, b, track } of jogs) (a.jogs ??= new Map()).set(b, along + 3 + ((end - 3) * (track + 1)) / (count + 1));
    along += wide;
  });

  for (const arrow of arrows) {
    if (arrow.back) continue;
    const { items } = arrow;
    arrow.points = [[items[0].along + items[0].size[0] / 2, port(items[0], items[1])]];
    items.forEach((item, i) => {
      if (item.holds) arrow.label = [item.along, item.across];
      const next = items[i + 1];
      const at = next && item.jogs?.get(next);
      if (at != null) arrow.points.push([at, port(item, next)], [at, port(next, item)]);
    });
    const goal = items.at(-1);
    arrow.points.push([goal.along - goal.size[0] / 2, port(goal, items.at(-2))]);
    // A line that is nearly straight ends next to the middle of its box and gets straight.
    arrow.points.forEach((p, i, list) => {
      const free = i === list.length - 1 ? Math.max(NEARLY, goal.size[1] / 2 - 6) : NEARLY;
      if (i && Math.abs(p[1] - list[i - 1][1]) <= free) p[1] = list[i - 1][1];
    });
    arrow.points = arrow.points.flatMap((p, i, list) => {
      const bend = p[0] - HEAD - 6;
      return i && p[0] !== list[i - 1][0] && p[1] !== list[i - 1][1] ? [[bend, list[i - 1][1]], [bend, p[1]], p] : [p];
    });
  }
  leadBack(rows, byName, arrows.filter((arrow) => arrow.back));
}

/** Arrows that lead back run next to all boxes, on the side where no box is in their way. */
function leadBack(rows, byName, arrows) {
  const rowOf = (item) => rows.findIndex((row) => row.includes(item));
  const edges = rows.map((row) => [
    Math.min(...row.map((item) => item.across - item.size[1] / 2)),
    Math.max(...row.map((item) => item.across + item.size[1] / 2)),
  ]);
  const ends = new Map();
  for (const arrow of arrows) {
    const [a, b] = [byName.get(arrow.from), byName.get(arrow.to)];
    Object.assign(arrow, { a, b, rows: [rowOf(b), rowOf(a)] });
    const right = rows[arrow.rows[0]].length - 1 - b.place + rows[arrow.rows[1]].length - 1 - a.place;
    arrow.side = right <= a.place + b.place ? 1 : 0;
  }
  // A loop at one box takes the side that the other arrows leave free.
  for (const loop of arrows.filter((arrow) => arrow.a === arrow.b)) {
    const { a, rows: [row] } = loop;
    const busy = arrows.some((o) => o !== loop && o.side === 1 && (o.a === a || o.b === a));
    if (busy && rows[row][0] === a) loop.side = 0;
  }
  arrows.sort((x, y) => x.rows[1] - x.rows[0] - (y.rows[1] - y.rows[0]));
  arrows.forEach((arrow, lane) => {
    const { a, b, side, rows: [first, final], size } = arrow;
    const sign = side ? 1 : -1;
    const covered = edges.slice(first, final + 1).map((edge) => sign * edge[side]);
    const itself = a === b;
    const half = size && !itself ? size[1] / 2 : 0;
    const across = Math.max(...covered) + gap.lane + half;
    arrow.lane = sign * across;
    const outside = across + half + (itself && size ? size[1] + 6 : 0);
    for (let r = first; r <= final; r++) edges[r][side] = sign * outside;
    for (const [item, order] of [[a, itself ? 1000 : lane], [b, 2000 - lane]]) {
      const key = `${item.name} ${side}`;
      if (!ends.has(key)) ends.set(key, []);
      ends.get(key).push({ arrow, order, item, start: order < 1500 });
    }
  });
  // Several lines at one side of a box share it, in an order in which they do not cross.
  for (const list of ends.values()) {
    list.sort((x, y) => x.order - y.order);
    list.forEach((end, i) => {
      const step = Math.min(18, (end.item.size[0] - 8) / list.length);
      end.arrow[end.start ? "leaves" : "arrives"] = end.item.along + (i - (list.length - 1) / 2) * step;
    });
  }
  for (const arrow of arrows) {
    const { a, b, side, lane, leaves, arrives, size } = arrow;
    const sign = side ? 1 : -1;
    const border = (item) => item.across + (sign * item.size[1]) / 2;
    arrow.points = [[leaves, border(a)], [leaves, lane], [arrives, lane], [arrives, border(b)]];
    if (size) arrow.label = [(leaves + arrives) / 2, a === b ? lane + sign * (6 + size[1] / 2) : lane];
  }
}

/** Adds the pictures of the boxes and arrows to a group. `flip` puts the layers from left to right. */
function drawLayers(boxes, arrows, flip) {
  const at = ([along, across]) => (flip ? [along, across] : [across, along]);
  for (const item of [...boxes, ...arrows.filter((a) => a.text)]) item.size = flip ? [item.wide, item.high] : [item.high, item.wide];
  arrange(boxes, arrows);
  for (const box of boxes) {
    box.middle = at([box.along, box.across]);
    if (box.bar) [box.wide, box.high] = at(box.size);
  }
  const corners = [
    ...boxes.flatMap(({ middle: [x, y], wide, high }) => [[x - wide / 2, y - high / 2], [x + wide / 2, y + high / 2]]),
    ...arrows.flatMap((arrow) => arrow.points.map(at)),
    ...arrows.filter((a) => a.label).flatMap((arrow) => {
      const [x, y] = at(arrow.label);
      return [[x - arrow.wide / 2, y - arrow.high / 2], [x + arrow.wide / 2, y + arrow.high / 2]];
    }),
  ];
  const [left, top] = [0, 1].map((i) => Math.min(...corners.map((c) => c[i])) - gap.margin);
  const [right, bottom] = [0, 1].map((i) => Math.max(...corners.map((c) => c[i])) + gap.margin);
  const move = ([x, y]) => [x - left, y - top];
  const parts = [];
  for (const arrow of arrows) {
    const points = arrow.points.map((p) => move(at(p)));
    const group = s("g", { class: `uml-arrow${arrow.dashed ? " dashed" : ""}`, "data-name": arrow.name });
    group.append(s("path", { class: "uml-line", d: route(points) }));
    if (arrow.end) group.append(head(arrow.end, points.at(-1), points.at(-2)));
    if (arrow.start) group.append(head(arrow.start, points[0], points[1]));
    if (arrow.label) {
      const [x, y] = move(at(arrow.label));
      group.append(
        s("rect", { class: "uml-label", x: x - arrow.wide / 2, y: y - arrow.high / 2, width: arrow.wide, height: arrow.high, rx: 4 }),
        ...write(arrow.text, x, y - arrow.text.height / 2));
    }
    parts.push(group);
  }
  for (const box of boxes) {
    const [x, y] = move(box.middle);
    parts.push(s("g", { class: `uml-box ${box.tone}`, "data-name": box.name }, ...box.draw(x, y, box.wide, box.high)));
  }
  return { width: right - left, height: bottom - top, parts };
}

/** Tries ways to draw a diagram, and takes the first one that fits into the page, or else the narrowest. */
function firstFit(room, ways) {
  let best = null;
  for (const way of ways) {
    const picture = way();
    if (picture.width <= room) return picture;
    if (!best || picture.width < best.width) best = picture;
  }
  return best;
}

function frame(root, { title, about, onPick }, place) {
  const svg = s("svg", { role: "img", "aria-label": about });
  const box = h("div", { class: "uml-stage" }, svg);
  root.append(h("figure", { class: "chart uml" }, ...(title ? [h("figcaption", {}, title)] : []), box));
  let marked = new Set();
  let drawn = 0;

  function show() {
    for (const part of svg.querySelectorAll("[data-name]")) {
      if (marked.has(part.dataset.name)) part.setAttribute("aria-current", "step");
      else part.removeAttribute("aria-current");
    }
  }

  function draw() {
    const room = box.clientWidth;
    if (!room || room === drawn) return;
    drawn = room;
    const { width, height, parts } = place(room);
    svg.replaceChildren(...parts);
    svg.setAttribute("viewBox", `0 0 ${Math.ceil(width)} ${Math.ceil(height)}`);
    const scale = Math.min(1, Math.max(SHRUNK, room / Math.ceil(width)));
    svg.setAttribute("width", Math.floor(scale * Math.ceil(width)));
    svg.setAttribute("height", Math.floor(scale * Math.ceil(height)));
    // A box that scrolls must be reachable with the keyboard.
    if (scale * width > room) box.tabIndex = 0;
    else box.removeAttribute("tabindex");
    show();
  }

  if (onPick) {
    svg.classList.add("picks");
    svg.addEventListener("click", (e) => {
      const name = e.target.closest("[data-name]")?.dataset.name;
      if (name) onPick(name);
    });
  }
  new ResizeObserver(draw).observe(box);
  draw();
  return {
    svg,
    /** Lights up the parts with these names, and only those. Without a name, nothing is lit. */
    mark(...names) {
      const next = new Set(names.flat().filter((name) => name != null));
      if (next.size === marked.size && [...next].every((name) => marked.has(name))) return;
      marked = next;
      show();
      const first = svg.querySelector("[aria-current]");
      if (!first || box.scrollWidth <= box.clientWidth) return;
      const [part, area] = [first.getBoundingClientRect(), box.getBoundingClientRect()];
      if (part.left < area.left || part.right > area.right) box.scrollLeft += part.left + part.width / 2 - area.left - area.width / 2;
    },
  };
}

/** A sentence for each arrow, for people who cannot see the picture. */
const inWords = (title, boxes, arrows) => {
  const silent = { start: "the start", end: "the end", bar: "a bar" };
  const names = new Map(boxes.map(([name, text, more]) => [name, text || silent[more?.kind] || name]));
  const steps = arrows.map(([from, to, text]) => `${names.get(from)} leads to ${names.get(to)}${text ? ` (${text})` : ""}`);
  return `Diagram${title ? `, ${title}` : ""}: ${steps.join("; ")}.`.replaceAll("\n", " ");
};

function shape([name, text = "", { kind = "action", tone, note } = {}], most) {
  if (kind === "bar") {
    const draw = (x, y, wide, high) => [s("rect", { class: "uml-dot", x: x - wide / 2, y: y - high / 2, width: wide, height: high, rx: 2 })];
    return { name, tone: "", bar: true, wide: 6, high: 6, draw };
  }
  if (kind === "start" || kind === "end") {
    const size = kind === "start" ? 16 : 20;
    const draw = (x, y) => [
      ...(kind === "end" ? [s("circle", { class: "uml-ring", cx: x, cy: y, r: 10 })] : []),
      s("circle", { class: "uml-dot", cx: x, cy: y, r: kind === "end" ? 6 : 8 }),
    ];
    return { name, tone: "", wide: size, high: size, draw };
  }
  const words = wrap(text, "bold", most);
  const more = note ? wrap(note, "plain", most) : { width: 0, height: 0 };
  const choice = kind === "choice";
  const slope = choice ? 14 : 0;
  const wide = Math.max(words.width, more.width) + gap.inside + 1.2 * slope;
  const high = words.height + more.height + (choice ? 14 : 18);
  const draw = (x, y) => {
    const [left, right, top, bottom] = [x - wide / 2, x + wide / 2, y - high / 2, y + high / 2];
    const outline = choice
      ? s("path", { class: "uml-shape", d: `M${left} ${y}L${left + slope} ${top}H${right - slope}L${right} ${y}L${right - slope} ${bottom}H${left + slope}Z` })
      : s("rect", { class: "uml-shape", x: left, y: top, width: wide, height: high, rx: { object: 0, state: 14 }[kind] ?? 7 });
    const start = y - (words.height + more.height) / 2;
    return [outline, ...write(words, x, start), ...(note ? write(more, x, start + words.height) : [])];
  };
  return { name, tone: tone ?? { choice: "plain", object: "s3" }[kind] ?? "s1", wide, high, draw };
}

function layered(root, options, boxOf, arrowOf) {
  const { boxes, arrows, title, about = inWords(title, boxes, arrows), direction = "auto" } = options;
  const way = (flip, most, spaces = ROOMY) => () => (gap = spaces, drawLayers(
    boxes.map((box) => boxOf(box, most)),
    arrows.map((arrow) => {
      const [from, to, text] = arrow;
      const words = text ? wrap(text, "plain", Math.min(0.8 * most, 120)) : null;
      return { from, to, name: `${from}>${to}`, end: "open", ...(words && { text: words, wide: words.width + 8, high: words.height + 2 }), ...arrowOf?.(arrow) };
    }), flip));
  const across = direction === "down" ? [] : [way(true, 150), way(true, 105)];
  const down = [way(false, 210), way(false, 150), way(false, 105), way(false, 80), way(false, 62, TIGHT), way(true, 62, TIGHT)];
  return frame(root, { ...options, about }, (room) => firstFit(room, [...across, ...down]));
}

/**
 * An activity diagram. `boxes` is a list of `[name, text, { kind, tone, note }]` with the kinds
 * `action`, `choice`, `object`, `start`, `end` and `bar` (wait for all, then go on side by side), and
 * the tones `s1`, `s3` and `plain`; the running part is orange. `arrows` is a list of
 * `[from, to, text]`. A click calls `onPick(name)`, which must be possible with the keyboard in
 * another way.
 */
export const activity = (root, options) => layered(root, options, shape);

/** A state machine. The boxes are states, and the text of an arrow says what causes the change. */
export const states = (root, options) =>
  layered(root, options, ([name, text, more], most) => shape([name, text, { kind: "state", ...more }], most));

/**
 * A class diagram. `boxes` is a list of `[name, title, { kind, fields, methods, tone }]`, and `arrows`
 * of `[from, to, text, "has" | "uses" | "is"]`.
 */
export const classes = (root, options) =>
  layered(root, options, ([name, title, { kind, fields = [], methods = [], tone = "s1" } = {}]) => {
    const sort = kind ? wrap(`«${kind}»`, "plain", 400) : { width: 0, height: 0 };
    const top = wrap(title, "bold", 400);
    const lists = [fields, methods].filter((list) => list.length).map((list) => wrap(list.join("\n"), "code", 400));
    const wide = Math.max(sort.width, top.width, ...lists.map((list) => list.width)) + 20;
    const cap = sort.height + top.height + 10;
    const high = cap + lists.reduce((sum, list) => sum + list.height + 10, 0);
    const draw = (x, y) => {
      const [left, start] = [x - wide / 2, y - high / 2];
      const parts = [
        s("rect", { class: "uml-shape body", x: left, y: start, width: wide, height: high, rx: 4 }),
        ...(kind ? write(sort, x, start + 5) : []),
        ...write(top, x, start + 5 + sort.height),
      ];
      let from = start + cap;
      for (const list of lists) {
        parts.push(s("path", { class: "uml-rule", d: `M${left} ${from}H${left + wide}` }), ...write(list, left + 10, from + 5, "start"));
        from += list.height + 10;
      }
      return parts;
    };
    return { name, tone, wide, high, draw };
  }, ([, , , kind = "uses"]) => ({
    has: { start: "diamond", end: null },
    uses: { end: "open", dashed: true },
    is: { start: "hollow", end: null },
  })[kind]);

/** Turns the nested steps of a sequence into a flat list with the start and the end of each group. */
const unfold = (steps, depth = 0) => steps.flatMap((step) => {
  if (!step.steps) return [{ ...step, depth }];
  return [{ ...step, opens: true, depth }, ...unfold(step.steps, depth + 1), { closes: true, depth }];
});

/** The parts of a sequence with room for `most` pixels of text in each line. */
function drawSequence(who, steps, room, most) {
  const titles = who.map(([, title]) => wrap(title, "bold", Math.min(110, most)));
  const wide = titles.map((title) => title.width + 22);
  const place = new Map(who.map(([name], i) => [name, i]));
  const rows = unfold(steps).map((step) => {
    if (step.closes) return step;
    const text = wrap(step.text, "plain", most);
    if (step.opens) return { ...step, text };
    if (step.note) return { ...step, text, at: place.get(step.note) };
    return { ...step, text, a: place.get(step.from), b: place.get(step.to) };
  });
  const deepest = Math.max(0, ...rows.map((row) => (row.opens ? row.depth + 1 : 0)));

  // Each text asks for a distance between two lifelines. Going from left to right satisfies them all.
  const wishes = who.slice(1).map((_, i) => [i, i + 1, (wide[i] + wide[i + 1]) / 2 + 10]);
  let [before, behind] = [wide[0] / 2, 0];
  for (const { a, b, at, text } of rows) {
    if (at != null) {
      const half = text.width / 2 + 10;
      if (at > 0) wishes.push([at - 1, at, half + 12]);
      else before = Math.max(before, half);
      if (at < who.length - 1) wishes.push([at, at + 1, half + 12]);
      else behind = Math.max(behind, half);
    } else if (a != null && a === b) {
      if (a < who.length - 1) wishes.push([a, a + 1, text.width + 44]);
      else behind = Math.max(behind, text.width + 34);
    } else if (a != null) {
      wishes.push([Math.min(a, b), Math.max(a, b), text.width + 26]);
    }
  }
  const x = who.map(() => 0);
  for (let i = 1; i < x.length; i++) x[i] = Math.max(...wishes.filter((w) => w[1] === i).map(([from, , far]) => x[from] + far));
  behind = Math.max(behind, wide.at(-1) / 2);
  const edge = MARGIN + 8 * deepest;
  const least = 2 * edge + before + x.at(-1) + behind;
  const stretch = Math.max(1, Math.min(1.7, 1 + (room - least) / (x.at(-1) || 1)));
  x.forEach((v, i) => (x[i] = edge + before + v * stretch));
  const width = x.at(-1) + behind + edge;

  const parts = [];
  const frames = [];
  const top = MARGIN + Math.max(...titles.map((title) => title.height)) + 16;
  let y = top + 8;
  for (const row of rows) {
    if (row.closes) {
      const open = frames.pop();
      const inset = MARGIN / 2 + 8 * row.depth;
      y += 12;
      parts.unshift(s("rect", { class: "uml-group", x: inset, y: open.y, width: width - 2 * inset, height: y - open.y, rx: 4 }));
      y += 4;
      continue;
    }
    const { text } = row;
    if (row.opens) {
      y += 12;
      frames.push({ y });
      const inset = MARGIN / 2 + 8 * row.depth;
      const kind = wrap(row.group, "bold", 200);
      parts.push(s("g", { class: "uml-group-name", "data-name": row.name },
        s("path", { class: "uml-tab", d: `M${inset} ${y}h${kind.width + 22}v${LINE - 4}l-8 8H${inset}Z` }),
        ...write(kind, inset + 7, y + 2, "start"),
        s("rect", { class: "uml-label", x: inset + kind.width + 26, y: y + 2, width: text.width + 8, height: text.height + 2, rx: 4 }),
        ...write(text, inset + kind.width + 30, y + 3, "start")));
      y += Math.max(LINE + 4, text.height + 4);
      continue;
    }
    const group = s("g", { class: `uml-arrow${row.reply ? " dashed" : ""}${row.lost ? " lost" : ""} ${row.tone ?? ""}`, "data-name": row.name });
    y += 10;
    if (row.at != null) {
      group.setAttribute("class", "uml-note");
      const [w, high] = [text.width + 20, text.height + 10];
      const left = x[row.at] - w / 2;
      group.append(s("path", { class: "uml-paper", d: `M${left} ${y}h${w - 8}l8 8v${high - 8}h${-w}Z` }), ...write(text, x[row.at], y + 5));
      y += high;
    } else if (row.a === row.b) {
      const from = x[row.a];
      const drop = Math.max(18, text.height);
      group.append(s("path", { class: "uml-line", d: route([[from, y], [from + 24, y], [from + 24, y + drop], [from, y + drop]]) }),
        head("solid", [from, y + drop], [from + 24, y + drop]), ...write(text, from + 31, y + (drop - text.height) / 2, "start"));
      y += drop;
    } else {
      const [from, goal] = [x[row.a], x[row.b]];
      const to = row.lost ? from + 0.7 * (goal - from) : goal;
      const middle = (from + (row.lost ? to : goal)) / 2;
      y += text.height + 5;
      group.append(
        s("rect", { class: "uml-label", x: middle - text.width / 2 - 4, y: y - text.height - 5, width: text.width + 8, height: text.height + 2, rx: 4 }),
        ...write(text, middle, y - text.height - 4),
        s("path", { class: "uml-line", d: `M${round(from)} ${y}H${round(to)}` }),
        row.lost
          ? s("path", { class: "uml-cross", d: `M${to - 5} ${y - 5}l10 10m0 -10l-10 10` })
          : head(row.reply ? "open" : "solid", [to, y], [from, y]));
      y += 2;
    }
    parts.push(group);
  }
  y += 14;
  const lines = x.map((at) => s("path", { class: "uml-life", d: `M${round(at)} ${top - 4}V${y}` }));
  const heads = who.map(([name, , { tone = "s1" } = {}], i) => {
    const [title, high] = [titles[i], top - MARGIN - 4];
    return s("g", { class: `uml-box ${tone}`, "data-name": name },
      s("rect", { class: "uml-shape", x: x[i] - wide[i] / 2, y: MARGIN, width: wide[i], height: high, rx: 4 }),
      ...write(title, x[i], MARGIN + (high - title.height) / 2));
  });
  return { width, height: y + MARGIN / 2, parts: [...lines, ...parts, ...heads] };
}

/**
 * A sequence diagram. `who` is a list of `[name, title, { tone }]`. A step is a message
 * `{ from, to, text, reply, lost }`, a note `{ note: who, text }`, or `{ group: "loop", text, steps }`.
 * Steps with a `name` can be marked.
 */
export function sequence(root, options) {
  const { who, steps, title } = options;
  const names = new Map(who);
  const said = unfold(steps).filter((step) => step.text).map(({ from, to, text, note, group, lost }) => {
    if (group) return `${group} ${text}`;
    if (note) return `${names.get(note)}: ${text}`;
    if (from === to) return `${names.get(from)}: ${text}`;
    return `${names.get(from)} to ${names.get(to)}: ${text}${lost ? " (lost)" : ""}`;
  });
  const about = options.about ?? `Diagram${title ? `, ${title}` : ""}: ${said.join("; ")}.`.replaceAll("\n", " ");
  return frame(root, { ...options, about }, (room) =>
    firstFit(room, [190, 140, 105, 80].map((most) => () => drawSequence(who, steps, room, most))));
}

// A demo reports which steps run, and a diagram elsewhere on the page follows. Either may start first.

const running = new Map();
const entry = (name) => running.get(name) ?? running.set(name, { steps: [], listeners: [] }).get(name);

export function report(name, ...steps) {
  const now = entry(name);
  now.steps = steps;
  for (const listener of now.listeners) listener(steps);
}

export function follow(name, diagram) {
  const now = entry(name);
  now.listeners.push((steps) => diagram.mark(...steps));
  diagram.mark(...now.steps);
}
