// A small square of weights slides over a picture and computes one pixel after the other.

import { View, colors, diverging, mix, rgb } from "../view.js";
import { caption, choice, controls, h, player, readouts, stage } from "../ui.js";
import { Pixels, divergingTable } from "../pixels.js";

const [WIDTH, HEIGHT] = [160, 120];
const [WIDE, HIGH] = [24, 18];
// The part of the picture that is enlarged: the top of the tower.
const [LEFT, TOP] = [22, 13];
const NOISE = 0.05;
const FILTERS = [["gauss", "Gaussian blur"], ["box", "Box blur"], ["median", "Median"], ["sobel-x", "Sobel →"], ["sobel-y", "Sobel ↓"]];
const minus = (v) => String(v).replace("-", "−");
const isSobel = (name) => name.startsWith("sobel");

export function mount(root, { testPictureGray, kernelWeights, filterGray }) {
  const filter = choice(root, "Filter", FILTERS, "gauss", () => {
    size.input.disabled = isSobel(filter.value);
    compute();
  });
  const split = h("div", { class: "triple" });
  root.append(split);
  const [input, numbersView, output] = [
    ["Before", "A part of the picture before the filter, with the square of the filter on it. Click a pixel to move the square."],
    ["Under the square", "The brightness of each pixel under the square, and its weight"],
    ["After", "The pixels that the filter has computed so far"],
  ].map(([title, label]) => {
    const box = h("div");
    split.append(box);
    box.append(h("h3", {}, title));
    return new View(stage(box, label, "low"), { flat: true });
  });
  const steps = player(root, { label: "Pixel", interval: 0.03, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { result: "Result for this pixel", square: "Multiplications per pixel", twice: "The same in two passes" });
  const bar = controls(root);
  const noise = bar.toggle("Noise: some pixels are black or white", true, () => compute());
  const size = bar.slider("Size of the square", { min: 2, max: 4, value: 2, format: (r) => `${2 * r + 1} × ${2 * r + 1}` }, () => compute());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const whole = ["The whole picture before", "The whole picture after"].map((title) => {
    const box = h("div");
    pair.append(box);
    box.append(h("h3", {}, title));
    return new View(stage(box, title, "low"), { flat: true });
  });

  const parts = [new Pixels(WIDE, HIGH), new Pixels(WIDE, HIGH)];
  const pictures = [new Pixels(WIDTH, HEIGHT), new Pixels(WIDTH, HEIGHT)];
  let before = [];
  let after = [];
  let weights = [];
  let frame = { x: 0, y: 0, scale: 1 };
  let dirty = true;

  const radius = () => (isSobel(filter.value) ? 1 : size.value);
  const at = (x, y) => (TOP + y) * WIDTH + LEFT + x;

  function compute() {
    before = testPictureGray(WIDTH, HEIGHT, noise.checked ? NOISE : 0);
    after = filterGray(before, WIDTH, filter.value, radius());
    weights = filter.value === "median" ? null : kernelWeights(filter.value, radius());
    const side = 2 * radius() + 1;
    numbers.set(weights ? { square: `${side} × ${side} = ${side * side}`, twice: `${side} + ${side} = ${2 * side}` } : { square: "none, it sorts", twice: "–" });
    pictures[0].gray(before);
    steps.setMax(WIDE * HIGH - 1);
    dirty = true;
  }

  /** The color of a result: gray, or blue and red for a change. */
  function painter() {
    if (!isSobel(filter.value)) return (v) => [v, v, v];
    const table = divergingTable();
    return (v) => table(v / 500);
  }

  function draw() {
    const [column, row] = [steps.step % WIDE, Math.floor(steps.step / WIDE)];
    const r = radius();
    const paint = painter();
    const empty = rgb(colors.stage);
    parts[0].paint((i) => paint0(before[at(i % WIDE, Math.floor(i / WIDE))]));
    parts[1].paint((i) => (i > steps.step ? empty : paint(after[at(i % WIDE, Math.floor(i / WIDE))])));
    pictures[1].paint((i) => paint(after[i]));

    input.clear();
    frame = parts[0].fit(input, { margin: 6 });
    square(input, column - r, row - r, 2 * r + 1, 2.5);
    square(input, column, row, 1, 2);
    output.clear();
    parts[1].fit(output, { margin: 6 });
    square(output, column, row, 1, 2.5);
    whole.forEach((view, i) => {
      view.clear();
      pictures[i].fit(view, { smooth: true });
    });
    drawNumbers(column, row, r);

    const value = after[at(column, row)];
    numbers.set({ result: minus(Math.round(value) || 0) });
    say(explain(column, row, r, value));
  }

  const paint0 = (v) => [v, v, v];

  function square(view, x, y, count, width) {
    const c = view.context;
    c.strokeStyle = colors.s2;
    c.lineWidth = width;
    c.strokeRect(frame.x + x * frame.scale, frame.y + y * frame.scale, count * frame.scale, count * frame.scale);
  }

  function drawNumbers(column, row, r) {
    const view = numbersView;
    view.clear();
    const c = view.context;
    const side = 2 * r + 1;
    const cell = Math.floor((Math.min(view.width, view.height) - 8) / side);
    const [x0, y0] = [(view.width - side * cell) / 2, (view.height - side * cell) / 2];
    const largest = weights ? Math.max(...weights.map(Math.abs)) : 1;
    const middle = after[at(column, row)];
    let marked = false;
    c.textAlign = "center";
    c.textBaseline = "middle";
    for (let i = 0; i < side * side; i++) {
      const [kx, ky] = [i % side, Math.floor(i / side)];
      const value = before[at(column + kx - r, row + ky - r)];
      const [x, y] = [x0 + kx * cell, y0 + ky * cell];
      // For the median, mark one pixel that has the result.
      const chosen = !weights && !marked && value === middle;
      marked ||= chosen;
      const fill = weights
        ? isSobel(filter.value) ? diverging((0.6 * weights[i]) / largest) : mix(colors.stage, colors.s1, (0.55 * weights[i]) / largest)
        : chosen ? colors.s2 : colors.stage;
      c.fillStyle = fill;
      c.fillRect(x, y, cell - 1, cell - 1);
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.strokeRect(x + 0.5, y + 0.5, cell - 2, cell - 2);
      const [red, green, blue] = rgb(fill);
      c.fillStyle = 0.299 * red + 0.587 * green + 0.114 * blue > 140 ? "#16181d" : "#ffffff";
      c.font = `600 ${Math.min(14, cell * 0.36)}px system-ui, sans-serif`;
      c.fillText(String(Math.round(value)), x + cell / 2, y + cell * (weights ? 0.34 : 0.5));
      if (!weights) continue;
      const w = weights[i];
      c.font = `${Math.min(12, cell * 0.29)}px system-ui, sans-serif`;
      c.fillText(isSobel(filter.value) ? `× ${minus(w)}` : `×${w < 0.0005 ? "0" : w.toFixed(3).slice(1)}`, x + cell / 2, y + cell * 0.7);
    }
  }

  function explain(column, row, r, value) {
    const count = (2 * r + 1) ** 2;
    const result = minus(Math.round(value) || 0);
    if (!weights) return `Sort the ${count} values and take the middle one: ${result}. A few black or white pixels are at the ends of this list, so they change nothing.`;
    if (isSobel(filter.value)) {
      const side = filter.value === "sobel-x" ? ["on the right", "on the left"] : ["below", "above"];
      return `The pixels ${side[0]} count plus and the pixels ${side[1]} count minus. The sum is ${result}, so ${Math.abs(value) < 40 ? "there is no clear edge" : value > 0 ? `it is brighter ${side[0]} (blue)` : `it is brighter ${side[1]} (red)`}.`;
    }
    return `Multiply each value by its weight and add up: ${result}. ${filter.value === "gauss" ? "Close pixels count more than far ones." : "All pixels count the same."}`;
  }

  const pick = (e) => {
    const box = input.canvas.getBoundingClientRect();
    const [x, y] = [(e.clientX - box.left - frame.x) / frame.scale, (e.clientY - box.top - frame.y) / frame.scale].map(Math.floor);
    if (x >= 0 && y >= 0 && x < WIDE && y < HIGH) steps.go(y * WIDE + x);
  };
  input.canvas.addEventListener("pointerdown", (e) => {
    input.canvas.setPointerCapture(e.pointerId);
    pick(e);
  });
  input.canvas.addEventListener("pointermove", (e) => e.buttons && pick(e));

  compute();
  const views = [input, numbersView, output, ...whole];
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !views.some((v) => v.dirty)) return;
      draw();
      dirty = false;
      views.forEach((v) => (v.dirty = false));
    },
  };
}
