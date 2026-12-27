// What a word is worth in a text: over the number of its copies, and over the length of the text.

import { View, colors } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { Plot, fixed, formula, fraction, live, onDrag, write } from "../language.js";

const AVERAGE = 40;
const MOST = { count: 20, length: 160, weight: 4 };

export function mount(root, { wordWeight }) {
  const canvas = stage(root, "Two curves. Left: the weight of a word over its count. Right: the weight over the length of the text.");
  canvas.classList.add("grab");
  legend(root, [["s1", "BM25"], ["s2", "Plain count"], ["s3", "Your text"]]);
  const bar = controls(root);
  const redraw = () => (dirty = true);
  const count = bar.slider("Copies of the word", { min: 1, max: MOST.count, value: 6 }, redraw);
  const length = bar.slider("Length of the text", { min: 5, max: MOST.length, value: 60, format: (v) => `${v} words` }, redraw);
  const k1 = bar.slider("k1", { min: 0, max: 3, step: 0.05, value: 1.2, format: (v) => v.toFixed(2) }, redraw);
  const b = bar.slider("b", { min: 0, max: 1, step: 0.01, value: 0.75, format: (v) => v.toFixed(2) }, redraw);
  const numbers = readouts(root, { weight: "Weight of these copies", first: "Weight of the first copy", next: "One more copy adds", limit: "Never more than" });
  const box = h("div");
  root.append(box);
  const show = formula(box,
    `weight = ${fraction("<var>f</var> · (<var>k</var><sub>1</sub> + 1)", "<var>f</var> + <var>k</var><sub>1</sub> · (1 − <var>b</var> + <var>b</var> · <var>L</var> / <var>A</var>)")}`,
    [
      ["<var>f</var>", "copies of the word in the text"],
      ["<var>L</var>", "length of the text"],
      ["<var>A</var>", "length of an average text, here 40 words"],
    ]);

  const view = new View(canvas, { flat: true });
  let dirty = true;
  let plots = [];
  let held = 0;
  const weight = (f, l) => wordWeight("bm25", f, l, AVERAGE, k1.value, b.value);

  onDrag(canvas, (x, y, first) => {
    if (first) held = plots.findIndex((p) => x > p.left - 20 && x < p.left + p.width + 20 && y > p.top - 20 && y < p.top + p.height + 20);
    if (held < 0) return false;
    const [value] = plots[held].from(x, y);
    const slider = held ? length : count;
    slider.value = Math.max(held ? 5 : 1, Math.round(value));
    dirty = true;
    return true;
  });

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const wide = width > 560;
    const [w, t] = wide ? [(width - 130) / 2, height - 80] : [width - 66, (height - 150) / 2];
    const boxes = wide ? [[44, 30, w, t], [width / 2 + 40, 30, w, t]] : [[44, 26, w, t], [44, t + 104, w, t]];
    const y = [0, MOST.weight];
    const copies = new Plot(view, boxes[0], [0, MOST.count], y);
    const lengths = new Plot(view, boxes[1], [0, MOST.length], y);
    plots = [copies, lengths];

    copies.axes("Copies of the word", "Weight", [0, 5, 10, 15, 20], [0, 1, 2, 3, 4]);
    copies.curve([[0, 0], [MOST.weight, MOST.weight]], colors.s2, 2.5, [7, 6]);
    const top = k1.value + 1;
    copies.curve([[0, top], [MOST.count, top]], colors.muted, 1, [3, 4]);
    copies.curve(Array.from({ length: MOST.count + 1 }, (_, f) => [f, f ? weight(f, length.value) : 0]), colors.s1);
    write(c, "k1 + 1", copies.at(MOST.count, top)[0], copies.at(0, top)[1] - 6, { align: "right", color: colors.muted, font: "12px system-ui, sans-serif" });

    lengths.axes("Length of the text", "Weight", [0, 40, 80, 120, 160], [0, 1, 2, 3, 4]);
    const [middle] = lengths.at(AVERAGE, 0);
    c.setLineDash([3, 4]);
    c.strokeStyle = colors.muted;
    c.beginPath();
    c.moveTo(middle, lengths.top);
    c.lineTo(middle, lengths.top + lengths.height);
    c.stroke();
    c.setLineDash([]);
    lengths.curve(Array.from({ length: MOST.length / 5 }, (_, i) => [5 * (i + 1), weight(count.value, 5 * (i + 1))]), colors.s1);
    write(c, "average", middle + 5, lengths.top + 12, { color: colors.muted, font: "12px system-ui, sans-serif" });

    const now = weight(count.value, length.value);
    copies.dot(count.value, now, colors.s3);
    lengths.dot(length.value, now, colors.s3);

    numbers.set({
      weight: fixed(now),
      first: fixed(weight(1, length.value)),
      next: `+${fixed(weight(count.value + 1, length.value) - now)}`,
      limit: fixed(top),
    });
    const [k, s] = [k1.value.toFixed(2), b.value.toFixed(2)];
    show(`weight = ${fraction(`${live(count.value, "s3")} · (${k} + 1)`, `${live(count.value, "s3")} + ${k} · (1 − ${s} + ${s} · ${live(length.value, "s3")} / ${AVERAGE})`)} = ${live(fixed(now))}`);
  }

  return {
    redraw,
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
