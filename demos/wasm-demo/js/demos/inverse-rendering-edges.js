// One corner of a triangle moves. Hard pixels jump, and the slope between the jumps is zero.

import { lineChart } from "../chart.js";
import { groups } from "../fields.js";
import { Pixels } from "../pixels.js";
import { View, colors, draggable, fade, rgb } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

const SIDE = 14;
/** Two corners stay, and the third one moves from left to right. The target has it at `GOAL`. */
const [FIXED, HEIGHT, GOAL] = [[2.3, 2.2, 3.1, 11.8], 6.4, 9.5];
const [FROM, TO] = [5, 13.5];
const MOVING = 4;
const signed = (v) => digits(v, 3).replace("-", "−");

export function mount(root, { outlinePicture, outlineCurve, outlineSlopes }) {
  const kind = choice(root, "Pixels", [["hard", "Hard pixels"], ["edges", "Exact pixels"], ["soft", "Soft edges"]], "hard", () => load());
  const row = h("div", { class: "pair" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const canvas = stage(left, "A triangle on large pixels. Drag its right corner. Points on its edges have an arrow in the direction in which they want to go.", "square");
  legend(left, [["s1", "The triangle"], ["s3", "Where it should be"], ["s2", "Points on the edges, and where they want to go"]]);
  const chart = lineChart(right, { title: "Difference to the target, for each place of the corner", x: "Place of the corner in pixels", y: "Difference", height: 300 });
  const numbers = readouts(right, { hard: "Slope of hard pixels", exact: "Slope of exact pixels, by small changes", edges: "The same, from points on the edges", soft: "Slope of soft edges" });
  const say = caption(root);
  const bar = controls(root);
  const place = bar.slider("Place of the corner", { min: FROM, max: TO, step: 0.05, value: 6.5, format: (v) => v.toFixed(2) }, () => load());
  const blur = bar.slider("Blur of soft edges", { min: 0.1, max: 3, step: 0.1, value: 0.6, format: (v) => `${v.toFixed(1)} pixels` }, () => load());
  const probes = bar.slider("Points on each edge", { min: 1, max: 100, value: 12 }, () => load());
  bar.button("Other points", () => ((seed += 1), load()));

  const shape = (x) => new Float64Array([...FIXED, x, HEIGHT]);
  const target = outlinePicture(shape(GOAL), SIDE, "edges", 1);
  const view = new View(canvas, { flat: true, target: [SIDE / 2, -SIDE / 2, 0], fit: [SIDE / 2, SIDE / 2] });
  const pixels = new Pixels(SIDE, SIDE);
  let seed = 1;
  let points = [];
  let picture = [];
  /** The curves of the chart, and the blur that they belong to. */
  let [rows, blurred] = [[], NaN];

  function load() {
    blur.input.disabled = kind.value !== "soft";
    probes.input.disabled = kind.value !== "edges";
    const corners = shape(place.value);
    picture = outlinePicture(corners, SIDE, kind.value, blur.value);
    // The curves do not depend on the place of the corner.
    if (blurred !== blur.value) rows = groups(outlineCurve(corners, MOVING, new Float64Array([FROM, TO]), 341, target, SIDE, blur.value), 4);
    blurred = blur.value;
    const line = (name, k, id, color) => ({ name, color, quiet: kind.value !== id, points: rows.map((r) => [r[0], r[k]]) });
    chart.update({ marker: place.value, series: [line("Hard pixels", 1, "hard", "s1"), line("Exact pixels", 2, "edges", "s1"), line("Soft edges", 3, "soft", "s1")] });
    const [exact, edges, soft, ...rest] = outlineSlopes(corners, MOVING, target, SIDE, blur.value, probes.value, seed);
    points = kind.value === "edges" ? groups(new Float64Array(rest), 5) : [];
    numbers.set({ hard: "0", exact: signed(exact), edges: signed(edges), soft: signed(soft) });
    say({
      hard: "A pixel belongs to the triangle if its middle is inside. While the corner moves, nothing happens for a while, and then one pixel jumps. On every flat piece, the slope is 0, so descent has no idea where to go.",
      edges: "Each pixel shows how much of it is covered. The difference is smooth now. Its slope comes from random points on the edges: each one sees whether its pixel is too bright or too dark, and pulls the edge in or out.",
      soft: "Each pixel feels how far away the nearest edge is. This gives a slope too, but of another picture: the corner with the smallest difference is not exactly at 9.5 any more, and more blur moves it further away.",
    }[kind.value]);
    view.dirty = true;
  }

  draggable(view, () => [{ at: [place.value, -HEIGHT, 0], reach: 60, move: ([x]) => ((place.value = x), load()) }]);

  function draw() {
    view.clear();
    const [low, high] = [rgb(colors.stage), rgb(colors.s1)];
    pixels.paint((i) => low.map((v, k) => Math.round(v + 0.75 * picture[i] * (high[k] - v))));
    const box = pixels.fit(view);
    const c = view.context;
    c.strokeStyle = fade(colors.muted, 0.3);
    c.lineWidth = 1;
    c.beginPath();
    for (let i = 0; i <= SIDE; i++) {
      c.moveTo(box.x + i * box.scale, box.y);
      c.lineTo(box.x + i * box.scale, box.y + SIDE * box.scale);
      c.moveTo(box.x, box.y + i * box.scale);
      c.lineTo(box.x + SIDE * box.scale, box.y + i * box.scale);
    }
    c.stroke();
    const triangle = (x) => groups(shape(x), 2).map(([a, b]) => [a, -b, 0]);
    view.polygon(triangle(GOAL), { stroke: colors.s3, width: 3 });
    view.polygon(triangle(place.value), { stroke: colors.s1, width: 3 });
    for (const [x, y, outX, outY, slope] of points) {
      view.dot([x, -y, 0], 2.5, colors.s2, { lift: 2, ring: false });
      const size = -0.6 * slope;
      if (Math.abs(size) > 0.03) view.arrow([x, -y, 0], [size * outX, -size * outY, 0], colors.s2, 1.8, 2);
    }
    view.dot([place.value, -HEIGHT, 0], 7, colors.s1, { lift: 3 });
    view.flush();
  }

  load();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
