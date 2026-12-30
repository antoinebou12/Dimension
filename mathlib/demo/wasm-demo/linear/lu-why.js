/**
 * Two reasons behind LU, each with a small demo: why the largest number goes first, and why one
 * keeps L and U. All results come from the library (`mathlib/src/linear/elimination.rs` and `Lu`).
 */
import { lineChart } from "../../demos/js/chart.js";
import { caption, choice, controls, digits, h, readouts } from "../../demos/js/ui.js";
import { gridRow, lab, matrixGrid, num, split } from "./matrix-grid.js";
import { readSteps } from "./lu.js";

/** x + y = 2 and a tiny number times x + y = 1. Both x and y are close to 1. */
const RIGHT = [1, 2];
const top = (power) => [10 ** -power, 1, 1, 1];

const tenTo = (p) => (p ? `10${[...String(p)].map((c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[c])).join("")}` : "1");

/** 1.2 million, 340 thousand, 5600 */
function many(x) {
  if (x >= 1e9) return `${digits(x / 1e9)} billion`;
  if (x >= 1e6) return `${digits(x / 1e6)} million`;
  return x >= 1e4 ? `${digits(x / 1e3)} thousand` : String(Math.round(x));
}

function mountPivot(root, { luSteps }) {
  const bar = h("div", { class: "lab-bar" });
  root.append(bar);
  const tiny = controls(bar).slider("The number on top is", { min: 0, max: 17, value: 8, format: (p) => tenTo(-p) }, () => change());
  const precision = choice(bar, "Precision", [["f32", "f32, 7 digits"], ["f64", "f64, 16 digits"]], "f32", () => change());
  const { picture: chartSide, numbers } = split(root);
  const chart = lineChart(chartSide, { title: "Largest error in x (the bottom line is 10⁻⁷ or less)", x: "zeros in front of the number on top", y: "error", log: true, height: 290 });
  const both = [false, true].map((swaps) => {
    const row = gridRow(numbers);
    row.classList.add("compact");
    const grid = (name, cols, options) => matrixGrid(row, { name, rows: 2, cols, ...options });
    return { swaps, start: grid(swaps ? "Larger number first" : "As it comes", 3, { bar: 2 }), lu: grid("L and U", 2), x: grid("x", 1) };
  });
  const say = caption(numbers);

  const last = (power, swaps, single) => readSteps(luSteps(2, top(power), RIGHT, swaps, single), 2).at(-1);
  /** The largest error in x, compared to f64 with swaps, which is right in all shown digits. */
  const error = (power, swaps, single) => {
    const right = last(power, true, false).x;
    return Math.max(...last(power, swaps, single).x.map((x, i) => Math.abs(x - right[i])));
  };
  const powers = Array.from({ length: 18 }, (_, i) => i);
  // Zero cannot be shown on this scale, so a perfect result sits on the lowest line.
  const line = (name, color, swaps, single) => ({ name, color, points: powers.map((p) => [p, Math.max(error(p, swaps, single), 1e-7)]) });
  const series = [line("f32 as it comes", "s2", false, true), line("f64 as it comes", "s4", false, false), line("f32, larger first", "s3", true, true)];

  function change() {
    const [power, single] = [tiny.value, precision.value === "f32"];
    chart.update({ series, marker: power });
    for (const { swaps, start, lu, x } of both) {
      const end = last(power, swaps, single);
      const a = top(power);
      const rows = end.order.flatMap((i) => [a[2 * i], a[2 * i + 1], RIGHT[i]]);
      const wrong = error(power, swaps, single) > 1e-3;
      start.set(rows, { mark: (r, c) => (r === 0 && c === 0 ? "pivot" : "") });
      lu.set(end.lu, { mark: (r, c) => (r > c ? "stored" : r === 1 ? "new" : "") });
      x.set(end.x, { name: wrong ? "x, wrong" : "x, right", mark: () => (wrong ? "col" : "new") });
    }
    const [factor, off] = [tenTo(power), error(power, false, single)];
    say(power === 0 ? "Both numbers in the first column have the same size, so the order does not matter. Move the slider."
      : off > 1e-3
        ? `Dividing by the tiny number gives a huge factor. 1 − ${factor} needs more digits than ${precision.value} has, so the 1 is ${off > 0.5 ? "lost" : "cut off in part"}, and x with it. With the larger number first, the factor is tiny, and nothing gets lost.`
        : `The factor is ${factor}. ${precision.value} has enough digits for 1 − ${factor}, so both ways still give the right x. The error grows with every further zero.`);
  }
  change();
}

function mountWork(root, { luWork, WasmLu, WasmMatrix, WasmVector }) {
  const bar = controls(root);
  const size = bar.slider("Unknowns n", { min: 10, max: 1000, step: 10, value: 200 }, () => change());
  const rights = bar.slider("Right sides", { min: 1, max: 500, value: 100 }, () => change());
  const { picture, numbers } = split(root);
  const chart = lineChart(picture, { title: "Multiplications for all right sides", x: "right sides", y: "millions", height: 290 });
  const out = readouts(numbers, { factor: "A = L U, once", solve: "Each b after that", again: "New start for each b", keep: "Keep L and U", saved: "Less work" });
  const say = caption(numbers);
  const button = controls(numbers).button("Measure on this computer", () => measure());
  const result = h("p", { class: "caption", role: "status" });
  numbers.append(result);

  function change() {
    const [n, k] = [size.value, rights.value];
    const [factor, solve] = luWork(n);
    const at = [1, 50, 100, 150, 200, 250, 300, 350, 400, 450, 500];
    chart.update({
      marker: k,
      series: [
        { name: "New start", color: "s2", points: at.map((c) => [c, (c * (factor + solve)) / 1e6]) },
        { name: "Keep L, U", color: "s1", points: at.map((c) => [c, (factor + c * solve) / 1e6]) },
      ],
    });
    const [again, keep] = [k * (factor + solve), factor + k * solve];
    out.set({ factor: many(factor), solve: many(solve), again: many(again), keep: many(keep), saved: `${digits(again / keep)} ×` });
    say(`Two triangles cost as much as ${num(Math.round(factor / solve))} right sides${n > 10 ? ", because n³/3 is n/3 times as much as n²" : ""}.`);
  }

  /** Real run times of the library for a random matrix with a strong diagonal. */
  function measure() {
    const n = Math.min(size.value, 600);
    button.disabled = true;
    result.textContent = "Working …";
    setTimeout(() => {
      const data = Array.from({ length: n * n }, (_, i) => Math.random() + (i % (n + 1) ? 0 : n));
      const [A, b] = [WasmMatrix.fromArray(n, n, data), WasmVector.fromArray(data.slice(0, n))];
      const mean = (work) => {
        let count = 0;
        const begin = performance.now();
        while (performance.now() - begin < 100 || !count) {
          work().free();
          count++;
        }
        return (performance.now() - begin) / count;
      };
      const lu = new WasmLu(A);
      const [factor, solve] = [mean(() => new WasmLu(A)), mean(() => lu.solve(b))];
      [A, b, lu].forEach((object) => object.free());
      const [once, each] = luWork(n);
      result.textContent = `n = ${n}: L and U took ${digits(factor)} ms, and one right side ${digits(solve)} ms. So one decomposition lasts as long as ${Math.round(factor / solve)} right sides. Counting says ${Math.round(once / each)}, but it leaves out the way through the memory.`;
      button.disabled = false;
    }, 30);
  }
  change();
}

lab("sec-lu", mountPivot, "lu-pivot");
lab("sec-lu", mountWork, "lu-work");
