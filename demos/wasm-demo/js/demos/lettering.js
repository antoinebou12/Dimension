// Your own text at any size, pixel by pixel, out of the strokes of a pen.

import { colors, mix, rgb } from "../view.js";
import { caption, controls, readouts } from "../ui.js";
import { count } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { field, groups, letters, setHeight, sheet, stroke } from "../flat.js";

// As in algorithms::rendering::lettering.
const [CAPITAL, TOP] = [7, 8.5];

export function mount(root, { letteringDraw, letteringPath }) {
  const bar = controls(root);
  const text = field(bar, "Text", { value: "Rough 85 %", max: 16, size: 16, onInput: () => compute() });
  const size = bar.slider("Height of a capital letter", { min: 5, max: 32, value: 9, format: (v) => `${v} pixels` }, () => compute());
  const pen = bar.slider("Pen", { min: 0.15, max: 1.2, step: 0.05, value: 0.45, format: (v) => (2 * v).toFixed(1) }, () => compute());
  const smooth = bar.toggle("Gray edges", true, () => compute());
  const path = bar.toggle("Show the path", false, () => (dirty = true));
  const view = sheet(root, "The text in its real size, and enlarged so that you see the pixels");
  const say = caption(root);
  const out = readouts(root, { picture: "Picture", gray: "Pixels with a part of the ink", strokes: "Strokes of the pen" });

  let picture = null;
  let strokes = [];
  let dirty = true;

  function compute() {
    const scale = size.value / CAPITAL;
    const [columns, ...values] = letteringDraw(text.value || " ", scale, pen.value);
    const ink = smooth.checked ? values : values.map((v) => (v > 0.5 ? 1 : 0));
    const margin = Math.ceil(pen.value * scale + 0.5);
    strokes = [];
    for (const [i, x, y] of groups(letteringPath(text.value), 3)) {
      (strokes[i] ??= []).push([margin + scale * x, scale * (TOP - y)]);
    }
    picture = { columns, rows: ink.length / columns, ink, pixels: null };
    out.set({
      picture: `${columns} × ${picture.rows}`,
      gray: count(ink.filter((v) => v > 0.02 && v < 0.98).length),
      strokes: strokes.length,
    });
    say(smooth.checked
      ? "Each pixel asks how far away the path of the pen is. At the border of the ink, it gets a part of the color, so the steps nearly vanish in the real size."
      : "Now a pixel has all of the ink or nothing. The slopes and curves get steps, also in the real size.");
    dirty = true;
  }

  function draw() {
    const { columns, rows, ink } = picture;
    if (!picture.pixels) {
      const [paper, black] = [rgb(colors.stage), rgb(mix(colors.stage, colors.ink, 0.92))];
      picture.pixels = new Pixels(columns, rows).paint((i) => paper.map((p, k) => p + (black[k] - p) * ink[i]));
    }
    const room = view.width - 24;
    const zoom = columns > room ? room / columns : Math.min(26, Math.floor(room / columns));
    const top = 34 + rows;
    setHeight(view, top + rows * zoom + 12);
    view.clear();
    const c = view.context;
    letters(c, "Real size", 12, 16, { align: "left", size: 12, color: colors.muted, weight: 400 });
    picture.pixels.draw(c, 80, 20 - rows / 2 + 2, columns, rows);
    const left = Math.round((view.width - columns * zoom) / 2);
    picture.pixels.draw(c, left, top, columns * zoom, rows * zoom, { smooth: zoom < 1 });
    if (zoom >= 6) {
      c.beginPath();
      for (let i = 0; i <= columns; i++) c.rect(left + i * zoom, top, 0, rows * zoom);
      for (let i = 0; i <= rows; i++) c.rect(left, top + i * zoom, columns * zoom, 0);
      c.strokeStyle = colors.line;
      c.lineWidth = 0.5;
      c.stroke();
    }
    if (!path.checked) return;
    for (const points of strokes) {
      stroke(c, points.map(([x, y]) => [left + zoom * x, top + zoom * y]), colors.s2, 2.5);
    }
  }

  compute();
  return {
    redraw() {
      picture.pixels = null;
      dirty = true;
    },
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
