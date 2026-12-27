// Softmax on its own: drag the scores and see the shares.

import { View, colors } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { block, fixed, formula, fraction, live, onDrag, write } from "../language.js";

const NAMES = ["A", "B", "C", "D", "E", "F"];
const START = [3, 2, 1, 0, -1, -2];
const [LOW, HIGH] = [-5, 5];

export function mount(root, { softmaxShares }) {
  const canvas = stage(root, "Six scores as bars that you can drag, and six shares as bars");
  canvas.classList.add("grab");
  const bar = controls(root);
  const temperature = bar.slider("Temperature T", { min: 0.1, max: 5, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => (dirty = true));
  bar.button("Add 1 to all scores", () => {
    if (Math.max(...scores) <= HIGH - 1) scores = scores.map((s) => s + 1);
    dirty = true;
  });
  bar.button("Reset", () => {
    scores = [...START];
    temperature.value = 1;
    dirty = true;
  });
  const numbers = readouts(root, { best: "Largest share", sum: "All shares together", ratio: "A compared with B" });
  const box = h("div");
  root.append(box);
  const show = formula(box, `share = ${fraction("e<sup><var>s</var> / <var>T</var></sup>", "sum of e<sup><var>s</var> / <var>T</var></sup> over all scores")}`, [
    ["<var>s</var>", "score, any number"],
    ["<var>T</var>", "temperature, more than 0"],
    ["e", "2.718…, the base of the natural logarithm"],
  ]);

  const view = new View(canvas, { flat: true });
  let scores = [...START];
  let chosen = 1;
  let dirty = true;
  let bars = null;

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const shares = softmaxShares(Float32Array.from(scores), temperature.value);
    const wide = width > 560;
    const boxes = wide
      ? [[16, 34, width / 2 - 36, height - 62], [width / 2 + 20, 34, width / 2 - 36, height - 62]]
      : [[16, 28, width - 32, height / 2 - 54], [16, height / 2 + 28, width - 32, height / 2 - 54]];
    const w = boxes[0][2] / NAMES.length;
    const title = (text, [x, y]) => write(c, text, x, y - 14, { edge: false, color: colors.muted, font: "600 12px system-ui, sans-serif" });
    const line = ([x, , size], y) => {
      c.fillStyle = colors.muted;
      c.fillRect(x, y - 0.5, size, 1);
    };

    // The scores: up is more than zero, down is less.
    const [left, top, , tall] = boxes[0];
    const at = (score) => top + ((HIGH - score) / (HIGH - LOW)) * tall;
    title("Scores: drag them", boxes[0]);
    scores.forEach((score, i) => {
      const x = left + i * w;
      if (i === chosen) block(c, x + 1, top - 4, w - 2, tall + 26, { stroke: colors.line });
      const [a, b] = [Math.min(at(score), at(0)), Math.max(at(score), at(0))];
      block(c, x + w * 0.2, a, w * 0.6, Math.max(1, b - a), { fill: colors.s1 });
      block(c, x + w * 0.14, at(score) - 4, w * 0.72, 8, { fill: colors.s1, stroke: colors.stage, radius: 4, line: 2 });
      write(c, fixed(score, 1), x + w / 2, at(score) + (score < 0 ? 20 : -10), { align: "center" });
      write(c, NAMES[i], x + w / 2, top + tall + 17, { align: "center", edge: false, color: colors.muted });
    });
    line(boxes[0], at(0));
    bars = { left, top, w, tall };

    // The shares grow from the ground, and 1 is the full height.
    const [x0, y0, , size] = boxes[1];
    title("Shares", boxes[1]);
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.strokeRect(x0, y0, boxes[1][2], size);
    shares.forEach((share, i) => {
      const x = x0 + i * w;
      block(c, x + w * 0.2, y0 + size * (1 - share), w * 0.6, Math.max(1, size * share), { fill: colors.s2 });
      write(c, `${fixed(100 * share, share < 0.0995 ? 1 : 0)}%`, x + w / 2, y0 + size * (1 - share) + (share > 0.93 ? 18 : -8), { align: "center" });
      write(c, NAMES[i], x + w / 2, y0 + size + 17, { align: "center", edge: false, color: colors.muted });
    });

    numbers.set({
      best: fixed(Math.max(...shares)),
      sum: fixed(shares.reduce((a, b) => a + b, 0)),
      ratio: `${fixed(shares[0] / shares[1], shares[0] / shares[1] < 100 ? 2 : 0)} times`,
    });
    const t = fixed(temperature.value, 1);
    show(`share of ${NAMES[chosen]} = ${fraction(`e<sup>${fixed(scores[chosen], 1)} / ${t}</sup>`, scores.map((s) => `e<sup>${fixed(s, 1)} / ${t}</sup>`).join(" + "))} = ${live(fixed(shares[chosen], 3), "s2")}`);
  }

  onDrag(canvas, (x, y, first) => {
    if (!bars) return false;
    const i = Math.floor((x - bars.left) / bars.w);
    if (first) {
      if (i < 0 || i >= NAMES.length || y < bars.top - 10 || y > bars.top + bars.tall + 22) return false;
      chosen = i;
    }
    const score = HIGH - ((y - bars.top) / bars.tall) * (HIGH - LOW);
    scores[chosen] = Math.round(Math.max(LOW, Math.min(HIGH, score)) * 10) / 10;
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const [move, change] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 0.1], ArrowDown: [0, -0.1] }[e.key] ?? [];
    if (move === undefined) return;
    e.preventDefault();
    chosen = (chosen + move + NAMES.length) % NAMES.length;
    scores[chosen] = Math.round(Math.max(LOW, Math.min(HIGH, scores[chosen] + change)) * 10) / 10;
    dirty = true;
  });

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
