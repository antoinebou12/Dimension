// Eight samples as a sum of eight cosine patterns, one pattern after the other.

import { View, colors, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { caption, controls, h, legend, player, readouts, stage } from "../../demos/js/ui.js";
import { bars, drawInto, largest, num, rootMeanSquare } from "./signals.js";

const N = 8;
const START = {
  hill: ["Hill", [1, 2.4, 4, 5.2, 5.4, 4.4, 2.6, 1.2]],
  slope: ["Slope", [-3.5, -2.5, -1.5, -0.5, 0.5, 1.5, 2.5, 3.5]],
  flat: ["All the same", [3, 3, 3, 3, 3, 3, 3, 3]],
  zigzag: ["Zigzag", [3, -3, 3, -3, 3, -3, 3, -3]],
  spike: ["One spike", [0, 0, 5, 0, 0, 0, 0, 0]],
};
const TOP = 6;
/** How much larger the pattern is drawn over the samples. */
const LARGER = 9;

export function mount(root, { dct2Forward, dct2Inverse, dct2Products }) {
  const split = h("div", { class: "triple" });
  root.append(split);
  const [input, products, sum] = [
    ["Your samples, and the pattern", "Eight samples as bars that can be dragged, with the current cosine pattern on top"],
    ["Sample × pattern", "The product of each sample with the pattern"],
    ["Sum of the patterns so far", "The patterns so far, each times its amount, added up"],
  ].map(([title, about]) => {
    const box = h("div");
    split.append(box);
    box.append(h("h3", {}, title));
    return new View(stage(box, about, "small"), { flat: true });
  });
  input.canvas.style.touchAction = "none";
  const steps = player(root, { label: "Pattern", interval: 1.6, onChange: () => (dirty = true) });
  const say = caption(root);
  const all = new View(stage(root, "All eight cosine patterns with the amount of each", "low"), { flat: true });
  all.canvas.id = "canvas-dct";
  legend(root, [["s1", "Samples"], ["s2", "Cosine pattern and its amount"], ["s3", "Sum so far"]]);
  const row = controls(root);
  const which = row.select("Samples", [...Object.entries(START).map(([id, [name]]) => [id, name]), ["own", "Your own"]], "hill", (id) => {
    if (id === "own") return;
    signal = Float64Array.from(START[id][1]);
    steps.restart();
    compute();
  });
  const out = readouts(root, { amount: "Amount of this pattern", error: "Typical error of the sum" });

  // The transform back of a single 1 is the pattern itself.
  const patterns = Array.from({ length: N }, (_, k) => dct2Inverse(Float64Array.from({ length: N }, (_, i) => Number(i === k))));
  /** The cosine through the eight values of a pattern. */
  const curve = (k) => Array.from({ length: 8 * N + 1 }, (_, i) => i / 8 - 0.5)
    .map((x) => [x, Math.sqrt((k ? 2 : 1) / N) * Math.cos((Math.PI * k * (2 * x + 1)) / (2 * N))]);
  let signal = Float64Array.from(START.hill[1]);
  let amounts;
  let dirty = true;
  let plot = null;

  function compute() {
    amounts = dct2Forward(signal);
    steps.setMax(N);
    dirty = true;
  }

  function sentence(k, error) {
    if (k < 0) return "Nothing is added yet. Each step takes one cosine pattern and asks how much of it is in the samples.";
    const name = k === 0 ? "The first pattern is flat, so it asks for the average." : `Pattern ${k} crosses zero ${k === 1 ? "once" : `${k} times`}.`;
    if (Math.abs(amounts[k]) < 0.005) return `${name} The products cancel out: nothing of this pattern is in the samples.`;
    const fit = `Multiply each sample with it and add up the eight products. The sum is ${num(amounts[k])}, and that is how much of this pattern goes into the result.`;
    return error < 0.005 ? `${name} ${fit} Now the sum is equal to the samples, and nothing is lost.` : `${name} ${fit}`;
  }

  function draw() {
    const k = steps.step - 1;
    const partial = dct2Inverse(amounts.map((v, i) => (i <= k ? v : 0)));
    const box = [12, 10, -12, -22];
    const numbers = (p) => {
      for (let i = 0; i < N; i++) p.label(p.px(i), p.bottom + 16, String(i), { align: "center", light: true, color: colors.muted });
      p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.muted, 1);
    };

    input.clear();
    const p = (plot = new Plot(input, { x: [-0.5, N - 0.5], y: [-TOP, TOP], box }));
    bars(p, signal, () => fade(colors.s1, 0.75), 3);
    numbers(p);
    if (k >= 0) {
      p.line(curve(k).map(([x, v]) => [x, LARGER * v]), colors.s2, 2.5);
      patterns[k].forEach((v, i) => p.dot([i, LARGER * v], 4, colors.s2));
    }

    products.clear();
    const each = k >= 0 ? dct2Products(signal, k) : new Float64Array(N);
    const q = new Plot(products, { x: [-0.5, N - 0.5], y: [-3, 3], box });
    if (k >= 0) bars(q, each, (i) => (each[i] < 0 ? fade(colors.s2, 0.45) : colors.s2), 3);
    numbers(q);
    if (k >= 0) q.label((q.left + q.right) / 2, 22, `add up: ${num(amounts[k])}`, { align: "center" });

    sum.clear();
    const r = new Plot(sum, { x: [-0.5, N - 0.5], y: [-TOP, TOP], box });
    bars(r, partial, () => fade(colors.s3, 0.75), 3);
    signal.forEach((v, i) => r.line([[i - 0.42, v], [i + 0.42, v]], colors.s1, 3));
    numbers(r);

    drawAll(k);
    const error = rootMeanSquare(signal, partial);
    out.set({ amount: k < 0 ? "–" : num(amounts[k]), error: num(error, 2) });
    say(sentence(k, error));
  }

  function drawAll(k) {
    all.clear();
    const { context: c, width, height } = all;
    // Two rows of four on a phone.
    const columns = width > 560 ? N : N / 2;
    const [w, tall] = [width / columns, height / (N / columns)];
    const most = Math.max(1, largest(amounts));
    for (let i = 0; i < N; i++) {
      const [x, y] = [(i % columns) * w, Math.floor(i / columns) * tall];
      const known = i <= k;
      if (i === k) {
        c.fillStyle = fade(colors.s2, 0.1);
        c.fillRect(x + 2, y + 2, w - 4, tall - 4);
      }
      const color = i === k ? colors.s2 : known ? colors.ink : colors.muted;
      const middle = y + 0.56 * tall;
      const p = new Plot(all, { x: [-0.5, N - 0.5], y: [-0.55, 0.55], box: [x + 10, y + 26, x + w - 10, middle] });
      p.stroke([[p.left, p.py(0)], [p.right, p.py(0)]], colors.line, 1);
      p.line(curve(i), known ? color : fade(colors.muted, 0.6), 2);
      patterns[i].forEach((v, j) => p.dot([j, v], 2.5, known ? color : colors.muted, { ring: false }));
      p.label(x + w / 2, y + 18, `Pattern ${i}`, { align: "center", color, size: 12 });
      const q = new Plot(all, { x: [0, 1], y: [-most, most], box: [x + 10, middle + 10, x + w - 10, y + tall - 8] });
      q.stroke([[x + w / 2 - 16, q.py(0)], [x + w / 2 + 16, q.py(0)]], colors.line, 1);
      if (!known) continue;
      const [a, b] = [q.py(0), q.py(amounts[i])];
      c.fillStyle = i === k ? colors.s2 : fade(colors.s2, 0.55);
      c.fillRect(x + w / 2 - 9, Math.min(a, b), 18, Math.max(1, Math.abs(a - b)));
      q.label(x + w / 2 + 14, (a + b) / 2 + 4, num(amounts[i], 2), { light: true, color });
    }
  }

  drawInto(input, () => plot, N, (i, v) => {
    if (which.value !== "own") which.value = "own";
    signal[i] = Math.round(v * 10) / 10;
    compute();
  });
  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const views = [input, products, sum, all];
      if (dirty || views.some((v) => v.dirty)) draw();
      dirty = false;
      for (const v of views) v.dirty = false;
    },
  };
}
