// A whole resin print: light, pull off the film, and down again, layer by layer.

import { View, colors, fade, mix, rgb } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Mask, Sheet, drawCutPart, hanging, label, pieces, sizeOf, unpackLines, unpackScreen, unpackTriangles } from "../slicer.js";
import { PARTS } from "./resin-slicing.js";

/** Millimeters that the plate goes up after each layer. */
const LIFT = 6;
/** Height of the resin in the vat. */
const LEVEL = 9;
/** Shares of a cycle: light, up, down. */
const PHASES = [0.4, 0.7, 1];
/** Seconds that the finished part stays before it starts again. */
const PAUSE = 4;
const WORDS = [
  "Light: the screen shows the picture of this layer. The thin film of resin above it gets hard, everywhere at once.",
  "Up: the plate pulls the new layer off the film at the bottom of the vat. Fresh resin flows in below.",
  "Down: the plate stops one layer higher than before.",
];
const clockText = (s) => `${Math.floor(s / 60)} min ${String(Math.round(s % 60)).padStart(2, "0")} s`;

export function mount(root, { ResinSlicer }) {
  const part = choice(root, "Part", PARTS, "pot", () => build());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side print" }, left, right));
  const canvas = stage(left, "The part rises upside down out of a vat of resin. Drag to turn it.", "tall grab");
  const flat = stage(right, "The picture on the screen below the vat");
  legend(right, [["bad", "Hangs on nothing"], ["s2", "Sealed resin that sucks"]]);

  const play = h("button", { type: "button", class: "play", onclick: () => toggle() }, "Pause");
  const slider = h("input", { id: "resin-layer", type: "range", min: 1, max: 50, value: 1, oninput: () => jump(Number(slider.value)) });
  const shown = h("output", { for: "resin-layer" });
  left.append(h("div", { class: "player" }, play, h("label", { for: "resin-layer" }, "Layer ", shown), slider));
  const say = caption(left);
  const bar = controls(right);
  const tilt = bar.slider("Turn the part over by", { min: 0, max: 180, step: 10, value: 0, format: (v) => `${v}°` }, () => build());
  const supports = bar.toggle("Put supports below islands", false, () => build());
  const numbers = readouts(root, { most: "Hardest pull", sealed: "Most sealed area", islands: "Islands", locked: "Resin locked in", time: "Time to print" });
  const chart = lineChart(root, { title: "Area that holds on to the film, layer by layer", x: "Layer", y: "mm²", format: (v) => digits(v), height: 220 });

  const view = new View(canvas, { target: [0, 17, 0], fit: [30, 25], yaw: -0.6, pitch: 0.13 });
  const sheet = new Sheet(flat);
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let slicer = null;
  let triangles = [];
  let columns = [];
  let size = [20, 20, 30];
  let screen = null;
  let series = [];
  let now = { k: -1 };
  /** Layers that are done. The fraction says where the cycle of the next one is. */
  let at = calm ? Infinity : 0;
  let playing = !calm;
  let dirty = true;

  function build() {
    slicer?.free();
    slicer = new ResinSlicer(part.value, tilt.value, 0.5, true, true, supports.checked);
    triangles = unpackTriangles(slicer.triangles());
    size = sizeOf(triangles);
    screen = unpackScreen(slicer.screen());
    const flatColumns = slicer.supports();
    columns = Array.from({ length: flatColumns.length / 5 }, (_, i) => flatColumns.slice(5 * i, 5 * i + 5));
    const all = slicer.summary();
    const rows = Array.from({ length: slicer.count }, (_, k) => all.subarray(5 * k, 5 * k + 5));
    const held = rows.map(([hard, sealed]) => hard + sealed);
    const most = held.indexOf(Math.max(...held));
    series = [
      { name: "with sealed", color: "s2", points: held.map((v, k) => [k + 1, v]) },
      { name: "hard only", color: "s1", points: rows.map(([hard], k) => [k + 1, hard]) },
    ];
    numbers.set({
      most: `layer ${most + 1}, ${digits(held[most])} mm²`,
      sealed: `${digits(Math.max(...rows.map((row) => row[1])))} mm²`,
      islands: String(rows.reduce((sum, row) => sum + row[3], 0)),
      locked: `${digits(slicer.locked)} mm³`,
      time: clockText(rows.reduce((sum, row) => sum + row[4], 0)),
    });
    slider.max = slicer.count;
    const high = slicer.count * slicer.thickness + LIFT;
    view.target = [0, 0.5 * high - 1, 0];
    view.fit = [Math.max(27, size[0] + 8), 0.5 * high + 6];
    view.resize();
    sheet.fit(size[0] + 3, 1.25 * (size[1] + 2));
    at = playing ? 0 : Math.min(at, slicer.count);
    now = { k: -1 };
    dirty = true;
  }

  function jump(number) {
    at = number - 1 + 0.2;
    playing = false;
    dirty = true;
  }

  function toggle() {
    playing = !playing;
    if (playing && at >= slicer.count) at = 0;
    dirty = true;
  }

  function read(k) {
    now = { k, light: slicer.light(k), cells: slicer.cells(k), outline: unpackLines(slicer.outline(k)) };
    slider.value = k + 1;
    chart.update({ series, marker: k + 1 });
  }

  const ease = (t) => t * t * (3 - 2 * t);

  function draw() {
    const over = at >= slicer.count;
    const k = Math.min(slicer.count - 1, Math.floor(at));
    if (k !== now.k || colors.stage !== now.theme) {
      read(k);
      now.theme = colors.stage;
      now.image = new Mask(screen).paint(pixelColor());
    }
    const share = over ? 1 : at - k;
    const phase = PHASES.findIndex((end) => share < end);
    const step = slicer.thickness;
    const up = over ? LIFT
      : phase === 0 ? 0
        : phase === 1 ? LIFT * ease((share - PHASES[0]) / (PHASES[1] - PHASES[0]))
          : step + (LIFT - step) * (1 - ease((share - PHASES[1]) / (1 - PHASES[1])));
    const printed = (phase === 0 ? k : k + 1) * step;
    shown.textContent = `${k + 1} of ${slicer.count}`;
    play.textContent = playing ? "Pause" : "Play";
    say(over ? "Done. Now turn the part over with the slider: the area that holds on to the film changes, and islands come and go." : WORDS[phase]);
    drawPrinter((k + 1) * step + up, printed, phase === 0);
    sheet.clear(`Picture of layer ${k + 1}`);
    sheet.image(now.image, screen);
    sheet.finish();
  }

  function pixelColor() {
    const dark = rgb(mix(colors.ink, colors.stage, colors.stage < "#888888" ? 0.88 : 0.12));
    const [sealed, loose] = [rgb(colors.s2), rgb(colors.bad)];
    return (i) => {
      if (now.cells[i] === 1) return [...dark.map((d, n) => 0.45 * d + 0.55 * sealed[n]), 255];
      const bright = now.cells[i] === 3 ? loose : [255, 255, 255];
      return [...dark.map((d, n) => d + ((bright[n] - d) * now.light[i]) / 255), 255];
    };
  }

  /** The printer from below to above: screen, light, resin, part, and plate at height `high`. */
  function drawPrinter(high, printed, lit) {
    view.pitch = Math.max(0.03, view.pitch);
    view.clear();
    const c = view.context;
    const [wide, deep] = [size[0] + 5, size[1] + 5];
    const ring = (y, more = 0) => [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => [a * (wide + more), y, b * (deep + more)]);
    const place = (p) => {
      const [x, y, z] = hanging(p);
      return [x, y + high, z];
    };
    box(ring(-3.2, 2), ring(-0.6, 2), mix(colors.shape, colors["ink-2"], 0.45));
    view.polygon(ring(-0.5), { fill: rgbText(rgb(mix(colors.ink, colors.stage, colors.stage < "#888888" ? 0.85 : 0.2))) });
    view.flush();
    if (lit) picture(c, -0.4, "#ffffff", 0.95);
    const resin = mix(colors["seq-0"], colors.s1, 0.35);
    // Walls of the vat that face away.
    walls(ring(0), ring(LEVEL + 3), false, fade(colors.shape, 0.25));
    const level = high - LEVEL;
    const below = level < printed;
    if (lit) glow(c, high - printed);
    if (below) drawPiece(level, printed, place);
    view.polygon(ring(LEVEL), { fill: fade(resin, 0.42), stroke: fade(resin, 0.9) });
    view.flush();
    walls(ring(0), ring(LEVEL), true, fade(resin, 0.3));
    drawPiece(-1, Math.min(level, printed), place);
    box(ring(high, 0), ring(high + 2.5, 0), mix(colors.shape, colors["ink-2"], 0.2));
    walls(ring(0), ring(LEVEL + 3), true, fade(colors.shape, 0.1), colors.muted);
    label(c, lit ? "Light" : "", 12, 22, { color: colors.s2 });
    const [, y] = view.project([wide, LEVEL, deep]);
    label(c, "resin", view.width - 12, y + 16, { align: "right", color: colors["ink-2"], size: 12 });
  }

  const rgbText = ([r, g, b]) => `rgb(${r}, ${g}, ${b})`;

  /** The part of the print between two of its heights. */
  function drawPiece(from, to, place) {
    if (to <= from) return;
    const step = slicer.thickness;
    for (const [x, y, radius, first, last] of columns) {
      const [a, b] = [Math.max(from, first * step), Math.min(to, last * step)];
      if (a < b) view.capsule(place([x, y, a]), place([x, y, b]), radius, colors.muted);
    }
    const upper = from > 0 ? triangles.flatMap((corners) => fan(pieces(corners, from)[1])) : triangles;
    drawCutPart(view, upper, to, place, { color: mix(colors.shape, colors.s1, 0.25), ghost: false });
  }

  const fan = (points) => points.slice(2).map((p, i) => [points[0], points[i + 1], p]);

  function walls(low, high, front, fill, stroke) {
    for (let i = 0; i < 4; i++) {
      const j = (i + 1) % 4;
      const face = [low[i], low[j], high[j], high[i]];
      const middle = [0, 1, 2].map((n) => face.reduce((sum, p) => sum + p[n], 0) / 4);
      const towards = view.toView([2 * middle[0], middle[1], 2 * middle[2]])[2] > view.toView(middle)[2];
      if (towards === front) view.polygon(face, { fill, stroke: stroke ?? fade(colors.muted, 0.6) });
    }
    view.flush();
  }

  function box(low, high, color) {
    walls(low, high, true, mix(color, "#000000", 0.15));
    view.polygon(high, { fill: color, stroke: colors.muted });
    view.flush();
  }

  /** The outline of the layer, flat at a height. */
  function picture(c, height, color, alpha) {
    c.beginPath();
    for (const { points } of now.outline) {
      points.forEach(([x, y], i) => {
        const p = view.project([x, height, y]);
        i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1]);
      });
      c.closePath();
    }
    c.fillStyle = fade(color, alpha);
    c.fill("nonzero");
  }

  /** Light on its way from the screen to the resin. */
  function glow(c, high) {
    for (let i = 0; i < 12; i++) picture(c, -0.4 + ((high + 0.4) * i) / 11, "#ffffff", 0.16);
    picture(c, high, colors.s2, 0.8);
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (playing) {
        at += dt / 1.1;
        if (at >= slicer.count + PAUSE) at = 0;
      }
      if (playing || dirty || view.dirty || sheet.view.dirty) draw();
      dirty = view.dirty = sheet.view.dirty = false;
    },
  };
}
