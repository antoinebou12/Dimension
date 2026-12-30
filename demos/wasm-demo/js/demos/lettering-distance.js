// One letter: the points it is drawn with, and the distance from every place to the path.

import { colors, mix, rgb } from "../view.js";
import { caption, choice, controls, h, readouts } from "../ui.js";
import { Pixels } from "../pixels.js";
import { groups, letters, pointer, sheet, stroke } from "../flat.js";

const LETTERS = ["S", "g", "R", "&", "8"].map((letter) => [letter, letter]);
/** Height of the picture in the unit of the letters: from under a g to over a bracket. */
const [HIGH, LOW] = [9.6, -3.4];

export function mount(root, { PenLetter, letteringPoints, letteringPath }) {
  const chosen = choice(root, "Letter", LETTERS, "S", () => pick());
  const columns = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  columns.append(left, right);
  root.append(columns);
  const view = sheet(left, "A letter as the path of a pen, with bands of equal distance around it", "tall");
  const out = readouts(right, { points: "Points of the drawing", distance: "Distance to the path", ink: "Ink here" });
  const bar = controls(right);
  const pen = bar.slider("Half of the pen", { min: 0.05, max: 1.5, step: 0.05, value: 0.45, format: (v) => v.toFixed(2) }, () => measure());
  const points = bar.toggle("Points of the drawing", true, () => (dirty = true));
  const say = caption(right);

  let letter = null;
  let drawing = [];
  let path = [];
  let place = [6, 5.6];
  let field = null;
  let dirty = true;

  function pick() {
    letter?.free();
    letter = new PenLetter(chosen.value);
    drawing = groups(letteringPoints(chosen.value), 4);
    path = [];
    for (const [i, x, y] of groups(letteringPath(chosen.value), 3)) (path[i] ??= []).push([x, y]);
    field = null;
    measure();
  }

  function measure() {
    const distance = letter.distance(...place);
    const inside = distance <= pen.value;
    out.set({ points: drawing.length, distance: distance.toFixed(2), ink: inside ? "yes" : "no" });
    say(inside
      ? "The path is closer than half of the pen, so there is ink."
      : "The circle just touches the path. It is larger than half of the pen, so there is no ink. Move the pointer over the picture.");
    dirty = true;
  }

  function layout() {
    const scale = view.height / (HIGH - LOW);
    const middle = view.width / 2 - (scale * letter.width) / 2;
    return { scale, to: ([x, y]) => [middle + scale * x, scale * (HIGH - y)], from: ([x, y]) => [(x - middle) / scale, HIGH - y / scale] };
  }

  /** The distances for all pixels. They do not depend on the pen, so they stay until the letter changes. */
  function distances(area) {
    if (field?.width === view.width && field.height === view.height) return field;
    const step = 2;
    const [wide, tall] = [Math.ceil(view.width / step), Math.ceil(view.height / step)];
    const [x, y] = area.from([0, 0]);
    const values = letter.distances(x, y, step / area.scale, wide, tall);
    return (field = { width: view.width, height: view.height, step, values, pixels: new Pixels(wide, tall) });
  }

  function draw() {
    const area = layout();
    const { values, pixels, step } = distances(area);
    const [paper, band, ink] = [colors.stage, colors.s1, mix(colors.stage, colors.ink, 0.85)].map(rgb);
    const blend = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t);
    pixels.paint((i) => {
      const outside = blend(paper, band, 0.42 * Math.max(0, 1 - Math.floor(2 * values[i]) / 9));
      const covered = Math.max(0, Math.min(1, ((pen.value - values[i]) * area.scale) / step + 0.5));
      return blend(outside, ink, covered);
    });
    view.clear();
    const c = view.context;
    pixels.draw(c, 0, 0, pixels.width * step, pixels.height * step, { smooth: true });
    for (const line of path) stroke(c, line.map(area.to), colors.s2, 2);
    if (points.checked) drawPoints(c, area);

    const [x, y] = area.to(place);
    const distance = letter.distance(...place);
    c.beginPath();
    c.arc(x, y, distance * area.scale, 0, 2 * Math.PI);
    c.strokeStyle = colors.s3;
    c.lineWidth = 2;
    c.stroke();
    dot(c, x, y, 4, colors.s3);
    letters(c, distance.toFixed(2), x, y - 14, { color: colors.ink, size: 13 });
  }

  function drawPoints(c, area) {
    drawing.forEach(([strokeOf, x, y, control], i) => {
      const next = drawing[i + 1];
      if (next?.[0] !== strokeOf || !(control || next[3])) return;
      stroke(c, [area.to([x, y]), area.to([next[1], next[2]])], colors.muted, 1, { dash: [4, 4] });
    });
    for (const [, x, y, control] of drawing) {
      const at = area.to([x, y]);
      dot(c, ...at, 5, control ? colors.stage : colors.s2, control ? colors.muted : colors.stage);
    }
  }

  function dot(c, x, y, radius, fill, border = colors.stage) {
    c.beginPath();
    c.arc(x, y, radius, 0, 2 * Math.PI);
    c.fillStyle = fill;
    c.fill();
    c.strokeStyle = border;
    c.lineWidth = 1.5;
    c.stroke();
  }

  for (const kind of ["pointermove", "pointerdown"]) {
    view.canvas.addEventListener(kind, (event) => {
      place = layout().from(pointer(view, event));
      measure();
    });
  }
  pick();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
