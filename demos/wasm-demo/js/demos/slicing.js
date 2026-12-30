// One layer of a filament print, from the cut through the triangles to the lines of G-code.

import { View, colors, fade, mix } from "../view.js";
import { algorithm, caption, choice, controls, digits, h, player, readouts, stage } from "../ui.js";
import {
  NozzlePath, PrintPainter, Sheet, drawCutPart, drawNozzle, drawPlate, facing, label, sizeOf, unpackLines, unpackTriangles, upright,
} from "../slicer.js";

/** Each part with a layer where a lot happens. */
export const PARTS = [["pot", "Flower pot"], ["arch", "Arch"], ["bracket", "Bracket"], ["pawn", "Pawn"], ["overlap", "Ball in a block"]];
const LAYERS = { pot: 33, arch: 39, bracket: 24, pawn: 31, overlap: 20 };
const LINES = [
  [0, "*for each* layer: hold a plane at the height z of its middle", "", 0],
  [1, "*for each* triangle with corners on both sides:", "", 1],
  [2, "t = (z − z₀) / (z₁ − z₀) on two of its edges", "two points, one line", 1],
  [1, "keep all these lines", "", 2],
  [1, "*join* lines that end and start on the same edge", "closed loops", 3],
  [1, "inside = places with a *winding number* above 0", "", 4],
  [1, "walls = the outline, moved inward by ½, 1½, … line widths", "", 5],
  [1, "infill = a pattern, cut off at the innermost wall", "", 6],
  [1, "overhang = this layer − (the layer below, grown by h · tan(angle))", "", 7],
  [0, "*from the top down*: support = overhangs and supports above − the part", "", 8],
  [0, "*for each* layer: go on with the nearest line that is left", "", 9],
  [1, "plastic = length · width · h / area of the filament", "one line of G-code", 10],
];
const LAST = 10;
/** Lines of G-code that are shown at once. */
const CODE = 7;
const percent = (t) => `${Math.round(100 * t)} %`;

export function mount(root, { FilamentSlicer }) {
  const part = choice(root, "Part", PARTS, "pot", (id) => {
    layer.input.max = 200;
    layer.value = LAYERS[id];
    build();
  });
  const pair = h("div", { class: "pair slicer" });
  root.append(pair);
  const canvas = stage(pair, "The part in 3D with the cutting plane. Drag to turn it.", "grab");
  const flat = stage(pair, "The cut from above, with the current result");
  const steps = player(root, { label: "Step", interval: 5, onChange: () => enter() });
  const say = caption(root);
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const mark = algorithm(left, LINES);
  const bar = controls(right);
  const layer = bar.slider("Layer", { min: 1, max: 60, value: LAYERS.pot }, () => read());
  const numbers = readouts(right, { height: "Height of the plane", first: "Triangles", second: "Loops" });
  const names = [...right.querySelectorAll(".readouts dt")];

  // Each step has its own controls.
  const extras = new Map();
  const extra = (step) => {
    const box = h("div", { hidden: true });
    right.append(box);
    extras.set(step, box);
    return controls(box);
  };
  const triangle = extra(1).slider("Triangle", { min: 1, max: 10, value: 1 }, () => {
    touched = true;
    read();
  });
  const missing = extra(3).toggle("Leave out one triangle", false, () => enter());
  const walls = extra(5).slider("Walls", { min: 1, max: 4, value: 2 }, () => build());
  const filling = extra(6);
  const pattern = filling.select("Pattern", [["grid", "Grid"], ["lines", "Lines"], ["triangles", "Triangles"], ["gyroid", "Gyroid"]], "grid", () => build());
  const density = filling.slider("Filled", { min: 5, max: 80, step: 5, value: 25, format: (v) => `${v} %` }, () => build());
  const steepest = extra(7).slider("A wall may lean by", { min: 10, max: 80, step: 5, value: 45, format: (v) => `${v}°` }, () => build());
  const order = extra(9).select("Go on with", [["near", "The nearest line"], ["next", "The next one in the list"]], "near", () => enter());
  const code = h("ol", { class: "code-steps gcode" }, ...Array.from({ length: CODE }, () => h("li")));
  extras.set(LAST, h("div", { hidden: true }, code));
  right.append(extras.get(LAST));

  const view = new View(canvas, { target: [0, 13, 0], fit: [29, 23], yaw: -0.55, pitch: 0.5 });
  const sheet = new Sheet(flat);
  const painter = new PrintPainter(view);
  let slicer = null;
  let triangles = [];
  let size = [20, 20, 30];
  let paths = {};
  /** Everything about the current layer. */
  let now = {};
  /** Seconds since this step began. Without motion, each step is shown when it is done. */
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const begin = calm ? 30 : 0;
  let clock = begin;
  let touched = false;
  /** Where the reader put the point that asks for its winding number. */
  let probe = null;
  let dirty = true;

  function build() {
    slicer?.free();
    slicer = new FilamentSlicer(part.value, 0, walls.value, pattern.value, density.value / 100, steepest.value, true);
    triangles = unpackTriangles(slicer.triangles());
    size = sizeOf(triangles);
    paths = Object.fromEntries([["near", true], ["next", false]].map(([name, nearest]) =>
      [name, new NozzlePath(slicer.moves(nearest), slicer.starts(nearest), slicer.lineWidth, slicer.thickness)]));
    layer.input.max = slicer.count;
    layer.value = Math.min(layer.value, slicer.count);
    view.target = [0, 0.46 * size[2], 0];
    sheet.fit(size[0] + 3, size[1] + 4);
    probe = null;
    touched = false;
    enter();
  }

  /** Reads the layer from Rust. */
  function read() {
    const k = layer.value - 1;
    const cuts = [];
    const gone = steps.step === 3 && missing.checked ? now.cuts?.[Math.floor(now.cuts.length / 3)]?.triangle : undefined;
    const flatCuts = slicer.cuts(k, gone);
    for (let i = 0; i < flatCuts.length; i += 7) {
      const [number, loop, closed, x0, y0, x1, y1] = flatCuts.subarray(i, i + 7);
      cuts.push({ triangle: number, loop, closed, points: [[x0, y0], [x1, y1]] });
    }
    const lines = Object.fromEntries(["outline", "solid", "walls", "inner", "infill", "carried", "overhangs"]
      .map((what) => [what, unpackLines(slicer.lines(k, what))]));
    const [area, overhang] = slicer.areas(k);
    now = { k, z: slicer.height(k), cuts, area, overhang, under: k ? unpackLines(slicer.lines(k - 1, "supports")) : [], ...lines };
    triangle.input.max = cuts.length;
    triangle.value = Math.min(triangle.value, cuts.length);
    if (steps.step !== 1) clock = begin;
    now.rank = new Map([...cuts].map((cut) => cut.triangle).sort((a, b) => a - b).map((number, i) => [number, i]));
    tell();
    dirty = true;
  }

  function enter() {
    clock = begin;
    touched = false;
    for (const [step, box] of extras) box.hidden = step !== steps.step;
    mark(steps.step);
    // The number of the missing triangle comes from the full list.
    now = {};
    if (steps.step === 3 && missing.checked) {
      const all = slicer.cuts(layer.value - 1, undefined);
      now = { cuts: Array.from({ length: all.length / 7 }, (_, i) => ({ triangle: all[7 * i] })) };
    }
    read();
  }

  /** Two numbers that fit to the step. */
  function show(first, one, second, two) {
    names[1].textContent = first;
    names[2].textContent = second;
    numbers.set({ height: `${now.z.toFixed(1)} mm`, first: one, second: two });
  }

  const loops = () => new Set(now.cuts.map((cut) => cut.loop)).size;
  const travel = (path) => {
    let long = 0;
    for (let i = path.first(now.k) + 1; i < path.first(now.k + 1); i++) if (path.kind(i) === 0) long += path.moves[6 * i + 5] * 150;
    return long;
  };

  function tell() {
    const { cuts, overhang } = now;
    const step = steps.step;
    const closed = cuts.every((cut) => cut.closed);
    const printed = () => paths.near.filament[paths.near.first(now.k + 1)] - paths.near.filament[paths.near.first(now.k)];
    if (step <= 2) show("Triangles of the part", String(triangles.length), "Cut by the plane", String(cuts.length));
    else if (step === 3) show("Lines", String(cuts.length), "Loops", closed ? String(loops()) : "not closed");
    else if (step === 4) show("Loops", String(loops()), "Area", `${digits(now.area)} mm²`);
    else if (step === 5) show("Walls", String(walls.value), "Width of a line", `${slicer.lineWidth} mm`);
    else if (step === 6) show("Lines of infill", String(now.infill.length), "Filled", `${density.value} %`);
    else if (step === 7) show("Area", `${digits(now.area)} mm²`, "Of that, overhang", `${digits(Math.max(0, overhang), 2)} mm²`);
    else if (step === 8) show("Overhang here", `${digits(Math.max(0, overhang), 2)} mm²`, "Supports below it", String(now.under.length));
    else if (step === 9) show("Way without printing", `${digits(travel(paths[order.value]))} mm`, "In the order of the list", `${digits(travel(paths.next))} mm`);
    else show("Filament for this layer", `${digits(printed())} mm`, "Thickness of a layer", `${slicer.thickness} mm`);
    say(words(step, closed));
  }

  function words(step, closed) {
    switch (step) {
      case 0: return `The part is a surface of triangles, nothing else. The printer needs to know what it looks like at a height of ${now.z.toFixed(1)} mm, so the slicer holds a plane there.`;
      case 1: return triangleWords();
      case 2: return "Every triangle that the plane meets gives one short line. Triangles that lie fully above or below give none. So far, this is only a heap of lines, in the order of the triangles.";
      case 3: return closed
        ? "Two triangles that share an edge also share the point where the plane crosses it. So each line goes on in the neighbor, until it comes back to its start. All lines have the part on their left. That is why the way around a hole runs the other way."
        : "Without this triangle, the line has no neighbor to go on, and the loop stays open. Such a mesh has no inside. Slicers try to repair it, or they refuse it.";
      case 4: return probeWords();
      case 5: return "The nozzle draws lines with a width. The middle of the first wall lies half a width inside of the outline, so that its outer side is right. The next walls follow one width further in. In a hole, “inward” means away from the hole.";
      case 6: return now.infill.length
        ? "Most of the inside can stay empty. The pattern is a set of endless lines, the same in the whole part. They cross the innermost wall at some places, and only the pieces in between are printed."
        : "The walls fill this layer, so there is no room for a pattern.";
      case 7: return now.overhang > 0.01
        ? `The dashed line shows how far the layer below can carry this one: its own shape, grown by ${digits(slicer.thickness * Math.tan((steepest.value * Math.PI) / 180), 2)} mm. The red part lies outside. It would be printed into the air.`
        : now.k ? "The dashed line shows how far the layer below can carry this one. Nothing sticks out here. Try another layer." : "This is the first layer. The plate carries it.";
      case 8: return now.under.length
        ? "Below an overhang, thin walls grow up from the plate or from the part. The slicer goes from the top layer down and hands the need for support to the layer below, until something is in the way. A small gap lets you break them off."
        : "Neither this layer nor one above it needs support here.";
      case 9: return order.value === "near"
        ? "Now the lines get an order. At the end of each one, the nozzle goes on with the line that begins nearest. The dashed ways print nothing. This is quick to compute and good, but not always the shortest tour."
        : "The nozzle takes the lines as they were found. It crosses the part again and again without printing.";
      default: return "Each line becomes one command: where to go, and with E, how much filament goes in on the way. A thin round thread goes in and a flat line comes out, with the same volume.";
    }
  }

  /** The cut triangle in its own plane: how high its corners are, and where the plane crosses. */
  function triangleWords() {
    const cut = now.cuts[triangle.value - 1];
    if (!cut) return "The plane does not meet any triangle here.";
    const t = shares(triangles[cut.triangle], now.z).map((share) => percent(share.t));
    return `The corners of this triangle are not all on one side of the plane. So the plane crosses two of its edges, here at ${t[0]} and ${t[1]} of the way up. The line between both points is a piece of the outline.`;
  }

  function shares(corners, z) {
    const out = [];
    for (let i = 0; i < 3; i++) {
      const [a, b] = [corners[i], corners[(i + 1) % 3]].sort((p, q) => p[2] - q[2]);
      if (a[2] < z && b[2] >= z) out.push({ a, b, t: (z - a[2]) / (b[2] - a[2]) });
    }
    return out;
  }

  function probeWords() {
    const [x, y] = place();
    const number = slicer.winding(now.k, x, y);
    const result = number > 0 ? "so the point is inside" : "so the point is outside";
    return `Look from the point to the right and count: +1 for a side that goes up, −1 for a side that goes down. The sum is ${number}, ${result}. It also works for holes, and where two bodies overlap. Drag the point.`;
  }

  /** The point that asks. It moves by itself until someone takes it. */
  const place = () => probe ?? [size[0] * 1.05 * Math.sin(0.35 * clock - 0.15), 0.12 * size[1]];

  function drawPart() {
    const step = steps.step;
    view.clear();
    drawPlate(view, 25);
    const c = view.context;
    if (step >= 5) {
      const path = paths[step === 9 ? order.value : "near"];
      painter.draw(path, step >= 9 ? progress(path) : until(step, path), { supports: step >= 8 });
      if (step === 7 || step === 8) flag(step === 7 ? 0.7 : 0.5);
      if (step >= 9) {
        const [x, y] = tip(path);
        drawNozzle(c, x, y, Math.min(1.2, view.width / 480));
      }
      label(c, `Printed up to ${(slicer.thickness * (now.k + (step === 8 ? 0 : 1))).toFixed(1)} mm`, 12, 22);
      return;
    }
    const shown = step === 2 ? sweep(now.cuts.length, 2.2) : 0;
    const chosen = step === 1 ? now.cuts[triangle.value - 1]?.triangle : -1;
    drawCutPart(view, triangles, now.z, upright, {
      marked: (i) => i === chosen || (step === 2 && now.rank.get(i) < shown),
      strength: step === 2 ? 0.55 : 0.9,
      between: drawPlane,
    });
    if (step === 1 && chosen >= 0 && now.cuts.length) {
      const three = triangles[chosen].map(upright);
      view.path([...three, three[0]], colors.ink, 2.5);
      for (const p of now.cuts[triangle.value - 1].points) view.dot(upright([...p, now.z]), 6, colors.s2, { lift: 100 });
      view.flush();
    }
    label(c, "The part and the plane", 12, 22);
  }

  function drawPlane() {
    const [wide, deep] = [size[0] + 3, size[1] + 3];
    const corners = [[-wide, -deep], [wide, -deep], [wide, deep], [-wide, deep]].map(([x, y]) => upright([x, y, now.z]));
    view.polygon(corners, { fill: fade(colors.s2, 0.14), stroke: colors.s2, width: 1.5 });
    view.flush();
    for (const { points } of now.solid) view.path([...points, points[0]].map(([x, y]) => upright([x, y, now.z])), colors.s2, 2.5);
  }

  /** How many of `count` things are shown by now, if all of them take `seconds`. */
  const sweep = (count, seconds) => Math.min(count, Math.ceil((clock / seconds) * count));

  /** The first move of this layer that the step does not show yet. */
  function until(step, path) {
    const [first, last] = [path.first(now.k), path.first(now.k + 1)];
    if (step === 8) return first;
    if (step === 7) return last;
    let end = first;
    for (let i = first; i < last; i++) if (path.kind(i) === 2 || (step === 6 && path.kind(i) === 3)) end = i + 1;
    if (step === 5) {
      end = first;
      while (end < last && path.kind(end) !== 3) end++;
    }
    return end;
  }

  /** The nozzle runs through the layer, waits, and starts again. */
  function progress(path) {
    const [first, last] = [path.first(now.k), path.first(now.k + 1)];
    if (calm) return last;
    const long = path.times[last] - path.times[first];
    const speed = Math.max(1, long / (steps.step === LAST ? 24 : 9));
    const time = Math.min(long, (clock * speed) % (long + 1.5 * speed));
    const { move, share } = path.at(path.times[first] + time);
    return Math.min(last, Math.max(first, move) + share);
  }

  function tip(path) {
    const at = progress(path);
    const i = Math.min(path.count - 1, Math.ceil(at) - 1);
    return view.project(upright(path.between(Math.max(0, i), at - i)));
  }

  /** Points out overhangs, or the supports, on top of the printed layer. */
  function flag(strength) {
    const c = view.context;
    c.beginPath();
    for (const { points } of now.overhangs) {
      points.forEach(([x, y], i) => {
        const p = view.project(upright([x, y, slicer.thickness * (now.k + 1)]));
        i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1]);
      });
      c.closePath();
    }
    c.fillStyle = fade(colors.bad, strength);
    c.fill("nonzero");
    c.strokeStyle = colors.bad;
    c.lineWidth = 1.5;
    c.stroke();
  }

  function drawTriangle() {
    const { view: page, c } = sheet;
    page.clear();
    const cut = now.cuts[triangle.value - 1];
    if (!cut) return;
    const corners = triangles[cut.triangle];
    const [from, to] = cut.points;
    const long = Math.hypot(to[0] - from[0], to[1] - from[1]) || 1;
    const along = [(to[0] - from[0]) / long, (to[1] - from[1]) / long];
    // The other direction in the triangle goes straight up its slope.
    const n = facing(corners);
    const up = Math.hypot(n[0], n[1]) || 1;
    const flat = corners.map((p) => [p[0] * along[0] + p[1] * along[1], (p[2] - now.z) / up]);
    const box = [0, 1].map((k) => [Math.min(...flat.map((p) => p[k]), 0), Math.max(...flat.map((p) => p[k]), 0)]);
    const mid = [0.5 * (Math.min(...flat.map((p) => p[0])) + Math.max(...flat.map((p) => p[0]))), 0.5 * (box[1][0] + box[1][1])];
    const wide = Math.max(...flat.map((p) => p[0])) - Math.min(...flat.map((p) => p[0]));
    const k = (page.height - 130) / Math.max(1, box[1][1] - box[1][0]);
    // Narrow triangles are drawn wider, or the two points would lie on top of each other.
    const kx = Math.min((page.width - 210) / wide, Math.max(k, 130 / wide));
    const at = ([x, y]) => [page.width / 2 + (x - mid[0]) * kx, page.height / 2 + 12 - (y - mid[1]) * k];
    const plane = at([0, 0])[1];
    const spots = flat.map(at);
    c.beginPath();
    spots.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.closePath();
    c.fillStyle = mix(colors.shape, colors.stage, 0.45);
    c.fill();
    c.strokeStyle = colors.ink;
    c.lineWidth = 2;
    c.lineJoin = "round";
    c.stroke();
    c.beginPath();
    c.moveTo(14, plane);
    c.lineTo(page.width - 14, plane);
    c.setLineDash([7, 5]);
    c.strokeStyle = colors.s2;
    c.stroke();
    c.setLineDash([]);
    const ends = cut.points.map((p) => [at([p[0] * along[0] + p[1] * along[1], 0])[0], plane]);
    c.beginPath();
    c.moveTo(...ends[0]);
    c.lineTo(...ends[1]);
    c.lineWidth = 5;
    c.lineCap = "round";
    c.stroke();
    for (const [x, y] of ends) {
      c.beginPath();
      c.arc(x, y, 6.5, 0, 7);
      c.fillStyle = colors.s2;
      c.strokeStyle = colors.stage;
      c.lineWidth = 2.5;
      c.fill();
      c.stroke();
    }
    label(c, `plane at ${now.z.toFixed(1)} mm`, 14, plane - 8, { color: colors.s2 });
    spots.forEach(([x, y], i) => {
      const above = corners[i][2] >= now.z;
      const twin = spots.findIndex((p, j) => j !== i && Math.abs(p[1] - y) < 24);
      const align = twin < 0 ? "center" : x <= spots[twin][0] ? "right" : "left";
      const dx = align === "center" ? 0 : align === "right" ? 10 : -10;
      label(c, `${corners[i][2].toFixed(1)} mm`, x + dx, y + (above ? -10 : 20), { align });
    });
    const both = shares(corners, now.z).map(({ a, b, t }) => ({ t, x: at([a, b].map((p) => [p[0] * along[0] + p[1] * along[1]]).reduce(([p], [q]) => [p + t * (q - p), 0]))[0] }));
    both.sort((a, b) => a.x - b.x);
    both.forEach(({ t, x }, i) => label(c, `t = ${t.toFixed(2)}`, x + (i ? 14 : -14), plane + 20, { align: i ? "left" : "right", color: colors.s2 }));
    label(c, "This triangle by itself", 12, 22);
  }

  function drawLayer() {
    const step = steps.step;
    if (step === 1) return drawTriangle();
    sheet.clear(step === 0 ? "The triangles from above" : "The layer from above");
    const { c } = sheet;
    if (step === 0) {
      sheet.stroke(triangles.map((points) => ({ points })), fade(colors.muted, 0.35), 0.8, { close: true });
    } else if (step === 2) {
      const shown = sweep(now.cuts.length, 2.2);
      const list = now.cuts.filter((cut) => now.rank.get(cut.triangle) < shown);
      [colors.s1, colors.s2].forEach((color, odd) => sheet.stroke(list.filter((_, i) => i % 2 === odd), color, 3));
      for (const { points } of list) for (const p of points) sheet.dot(p, 2.2, colors.ink);
    } else if (step === 3) drawLoops();
    else if (step === 4) drawInside();
    else if (step >= 9) drawTour();
    else drawAreas(step);
    c.setLineDash([]);
    sheet.finish();
  }

  function drawLoops() {
    const groups = Map.groupBy(now.cuts, (cut) => cut.loop);
    for (const cuts of groups.values()) {
      const points = cuts.map((cut) => cut.points[0]);
      const closed = cuts[0].closed === 1;
      const area = points.reduce((sum, [x, y], i) => sum + x * points[(i + 1) % points.length][1] - y * points[(i + 1) % points.length][0], 0);
      const color = !closed ? colors.bad : area > 0 ? colors.s1 : colors.s2;
      if (!closed) points.push(cuts.at(-1).points[1]);
      const shown = Math.min(points.length, 1 + sweep(points.length, 2.5));
      sheet.stroke([{ points }], fade(color, 0.25), 3, { close: closed });
      sheet.stroke([{ points: points.slice(0, shown) }], color, 3.5, { close: closed && shown === points.length });
      if (shown === points.length) {
        if (closed) sheet.heads(points, color);
        else {
          for (const p of [points[0], points.at(-1)]) sheet.dot(p, 6, colors.bad);
          const [x, y] = sheet.at(points[0]);
          label(sheet.c, "gap", x + (x > sheet.view.width - 60 ? -12 : 12), y - 10, { color: colors.bad, align: x > sheet.view.width - 60 ? "right" : "left" });
        }
      } else sheet.dot(points[shown - 1], 6, color);
    }
  }

  function drawInside() {
    const { c, view: page } = sheet;
    sheet.fill(now.outline, fade(colors.s1, 0.22));
    sheet.stroke(now.outline, colors.s1, 2.5, { close: true });
    const [x, y] = place();
    const hits = slicer.view(now.k, x, y);
    const [px, py] = sheet.at([x, y]);
    c.beginPath();
    c.moveTo(px, py);
    c.lineTo(page.width, py);
    c.setLineDash([6, 5]);
    c.strokeStyle = colors.s2;
    c.lineWidth = 2;
    c.stroke();
    c.setLineDash([]);
    for (let i = 0; i < hits.length; i += 2) {
      const up = hits[i + 1] > 0;
      sheet.dot([hits[i], y], 5, up ? colors.good : colors.bad);
      label(c, up ? "+1" : "−1", sheet.at([hits[i], y])[0], py + (i % 4 ? 24 : -13), { align: "center", color: up ? colors.good : colors.bad, size: 14 });
    }
    const number = slicer.winding(now.k, x, y);
    c.beginPath();
    c.arc(px, py, 14, 0, 7);
    c.fillStyle = number > 0 ? colors.s1 : mix(colors["ink-2"], colors.stage, 0.1);
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    c.fill();
    c.font = "700 15px system-ui, sans-serif";
    c.textAlign = "center";
    c.fillStyle = colors.stage;
    c.fillText(String(number), px, py + 5);
    c.textAlign = "left";
  }

  function drawAreas(step) {
    const width = slicer.lineWidth;
    sheet.fill(now.solid, fade(colors.shape, step === 7 ? 0.45 : 0.25));
    if (step === 7) {
      sheet.stroke(now.solid, colors.s1, 2.5, { close: true });
      sheet.fill(now.overhangs, colors.bad);
      sheet.stroke(now.carried, colors.ink, 1.8, { close: true, dash: [6, 5] });
      return;
    }
    if (step === 8) {
      sheet.stroke(now.solid, colors.s1, 2.5, { close: true });
      sheet.fill(now.overhangs, fade(colors.bad, 0.4));
      sheet.stroke(now.under, mix(colors.shape, colors["ink-2"], 0.55), 0.9 * width, { real: true });
      return;
    }
    const rings = step === 5 ? Math.min(walls.value, 1 + Math.floor(clock / 1.1)) : walls.value;
    if (step === 6) {
      const spread = Math.min(1, clock / 1.2);
      sheet.stroke(now.infill.slice(0, Math.ceil(now.infill.length * spread)), colors.s3, 0.9 * width, { real: true });
    }
    sheet.stroke(now.walls.filter(({ tag }) => tag < rings), fade(colors.s1, step === 5 ? 1 : 0.75), 0.9 * width, { close: true, real: true });
    if (step === 5) sheet.stroke(now.walls.filter(({ tag }) => tag < rings), colors.stage, 1.2, { close: true });
    sheet.stroke(now.solid, colors.ink, 1.3, { close: true });
  }

  /** The nozzle on its way through the layer. */
  function drawTour() {
    const { c } = sheet;
    const path = paths[steps.step === 9 ? order.value : "near"];
    const at = progress(path);
    const first = path.first(now.k) + 1;
    const last = path.first(now.k + 1);
    const color = [null, mix(colors.shape, colors["ink-2"], 0.4), colors.s1, colors.s3];
    sheet.fill(now.solid, fade(colors.shape, 0.25));
    for (const kind of [1, 3, 2]) {
      const [done, ahead] = [[], []];
      for (let i = first; i < last; i++) {
        if (path.kind(i) !== kind) continue;
        const points = [path.from(i), path.to(i)].map(([x, y]) => [x, y]);
        if (i < at) done.push({ points: i + 1 > at ? [points[0], path.between(i, at - i).slice(0, 2)] : points });
        if (i + 1 > at) ahead.push({ points });
      }
      sheet.stroke(ahead, fade(color[kind], 0.2), 1.5);
      sheet.stroke(done, color[kind], 0.85 * path.width, { real: true });
    }
    const ways = [];
    for (let i = first; i < Math.min(last, at); i++) if (path.kind(i) === 0) ways.push({ points: [path.from(i), path.to(i)] });
    sheet.stroke(ways, colors.ink, 1.5, { dash: [4, 4] });
    const i = Math.max(0, Math.min(path.count - 1, Math.ceil(at) - 1));
    const [x, y] = sheet.at(path.between(i, at - i));
    drawNozzle(c, x, y, 0.85);
    if (steps.step === LAST) listing(i);
  }

  /** The commands around the current one. */
  function listing(at) {
    const start = Math.max(0, at - Math.floor(CODE / 2));
    [...code.children].forEach((row, i) => {
      const text = slicer.line(true, start + i);
      if (row.textContent !== text) row.textContent = text;
      row.classList.toggle("on", start + i === at);
    });
    code.style.counterReset = `line ${start}`;
  }

  flat.addEventListener("pointerdown", (e) => {
    if (steps.step !== 4) return;
    flat.setPointerCapture(e.pointerId);
    probe = sheet.place(e);
    tell();
    dirty = true;
  });
  flat.addEventListener("pointermove", (e) => {
    if (steps.step === 4) flat.style.cursor = "grab";
    else flat.style.cursor = "";
    if (steps.step !== 4 || !e.buttons) return;
    probe = sheet.place(e);
    tell();
    dirty = true;
  });

  build();
  steps.setMax(LAST);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const step = steps.step;
      const before = clock;
      if (!calm) clock += dt;
      if (step === 1 && !touched && !calm && Math.floor(clock / 0.9) !== Math.floor(before / 0.9)) {
        // Pass a few triangles, and stop when someone takes the slider.
        triangle.value = 1 + ((triangle.value + 2) % now.cuts.length);
        tell();
        dirty = true;
      }
      if (step === 4 && !probe) tell();
      const moving = (step === 2 && before < 2.4) || (step === 3 && before < 2.8) || (step === 4 && !probe) || (step === 5 && before < 5) || (step === 6 && before < 1.4) || step >= 9;
      if (dirty || moving || view.dirty || sheet.view.dirty) {
        drawPart();
        drawLayer();
      }
      dirty = view.dirty = sheet.view.dirty = false;
    },
  };
}
