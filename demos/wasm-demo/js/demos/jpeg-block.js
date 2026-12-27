// One block of 8 × 8 pixels on its way into the file and back, with the real numbers of each stage.

import { View, colors, diverging, rgb } from "../view.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [WIDTH, HEIGHT] = [256, 192];
const [COLUMNS, ROWS] = [WIDTH / 8, HEIGHT / 8];
const CHANNELS = ["Brightness", "Blue against yellow", "Red against green"];
const FORMULAS = [
  (r, g, b) => `0.299 × ${r} + 0.587 × ${g} + 0.114 × ${b}`,
  (r, g, b) => `−0.169 × ${r} − 0.331 × ${g} + 0.5 × ${b} + 128`,
  (r, g, b) => `0.5 × ${r} − 0.419 × ${g} − 0.081 × ${b} + 128`,
];
const minus = (v) => String(v).replace("-", "−");
const round = (v) => minus(Math.round(v) || 0);
const gray = (v) => Array(3).fill(Math.round(Math.max(0, Math.min(255, v))));

export function mount(root, { testPicture, jpegBlock, jpegSymbols, jpegZigzag }) {
  const split = h("div", { class: "triple" });
  root.append(split);
  const boxes = [0, 1, 2].map(() => h("div"));
  split.append(...boxes);
  boxes[0].append(h("h3", {}, "Pick a block"));
  const picture = new View(stage(boxes[0], "The picture with the chosen block. Click another one, or use the arrow keys.", "low"), { flat: true });
  const titles = [h("h3"), h("h3")];
  const grids = [1, 2].map((i) => {
    boxes[i].append(titles[i - 1]);
    return new View(stage(boxes[i], ["The 64 numbers before this step", "The 64 numbers after this step"][i - 1], "low"), { flat: true });
  });
  const steps = player(root, { label: "Step", interval: 3.2, onChange: () => (dirty = true) });
  const say = caption(root);
  const file = h("div");
  root.append(file);
  file.append(h("h3", {}, "The bits of this block in the file"));
  const list = h("ol", { class: "symbols" });
  file.append(list);
  const numbers = readouts(root, { bits: "Bits in the file", raw: "Bits before", nonzero: "Numbers that are not zero", error: "Largest error of a pixel" });
  const bar = controls(root);
  const quality = bar.slider("Quality", { min: 1, max: 100, value: 50 }, () => compute());
  const channel = bar.select("Channel", CHANNELS.map((name, i) => [String(i), name]), "0", () => compute());

  const rgbs = testPicture(WIDTH, HEIGHT);
  const image = new Pixels(WIDTH, HEIGHT).rgb(rgbs);
  const zigzag = jpegZigzag();
  let place = [6, 4];
  let frame = { x: 0, y: 0, scale: 1 };
  let parts = {};
  let dirty = true;

  function compute() {
    const all = jpegBlock(rgbs, WIDTH, ...place, Number(channel.value), quality.value);
    const [centered, coefficients, table, levels, scaled, restored] = [0, 1, 2, 3, 4, 5].map((k) => all.slice(64 * k, 64 * k + 64));
    const pixels = Array.from({ length: 64 }, (_, i) => {
      const at = 3 * ((8 * place[1] + Math.floor(i / 8)) * WIDTH + 8 * place[0] + (i % 8));
      return Array.from(rgbs.slice(at, at + 3));
    });
    const flat = jpegSymbols(new Int16Array(levels), all[384], channel.value !== "0");
    const symbols = Array.from({ length: flat.length / 6 }, (_, k) => flat.slice(6 * k, 6 * k + 6));
    parts = { centered, coefficients, table, levels, scaled, restored, pixels, symbols, before: all[384] };
    const count = levels.filter((v) => v !== 0).length;
    const bits = symbols.reduce((sum, s) => sum + s[3] + s[5], 0);
    numbers.set({ bits, raw: "64 × 8 = 512", nonzero: `${count} of 64`, error: digits(Math.max(...restored.map((v, i) => Math.abs(v - centered[i]))), 2) });
    list.replaceChildren(...symbols.map(symbolItem));
    steps.setMax(6);
    dirty = true;
  }

  function symbolItem([zeros, value, code, length, bits, size], i) {
    const text = i === 0 ? `change ${minus(value)}` : value === 0 ? (zeros === 15 ? "16 zeros" : "the rest is zero") : zeros ? `${zeros} ${zeros === 1 ? "zero" : "zeros"}, ${minus(value)}` : minus(value);
    const part = (v, n, color) => (n ? h("b", { style: `background: var(--${color})` }, v.toString(2).padStart(n, "0")) : "");
    return h("li", {}, h("span", {}, text), h("span", { class: "bit-row" }, part(code, length, "s1"), part(bits, size, "s2")));
  }

  /** What each step shows on the left and on the right. */
  function scenes() {
    const { centered, coefficients, table, levels, scaled, restored, pixels, before } = parts;
    const c = Number(channel.value);
    const pixel = { name: "Pixels in color", cell: (i) => ({ fill: pixels[i], text: "" }) };
    const plain = { name: `${CHANNELS[c]}, 0 to 255`, cell: (i) => ({ fill: gray(centered[i] + 128), text: round(centered[i] + 128) }) };
    const shifted = { name: `${CHANNELS[c]} − 128`, cell: (i) => ({ fill: gray(centered[i] + 128), text: round(centered[i]) }) };
    const waves = { name: "Amount of each pattern", cell: (i) => ({ fill: signed(coefficients[i], 100), text: round(coefficients[i]) }) };
    const divide = { name: "Amount ÷ step", cell: (i) => ({ fill: signed(coefficients[i], 100), text: round(coefficients[i]), small: `÷ ${table[i]}` }) };
    const rounded = { name: "Rounded", cell: (i) => ({ fill: signed(levels[i], 12), text: round(levels[i]) }) };
    const times = { name: "Rounded × step", cell: (i) => ({ fill: signed(scaled[i], 100), text: round(scaled[i]) }) };
    const back = { name: "What you see in the end", cell: (i) => ({ fill: gray(restored[i] + 128), text: round(restored[i] + 128) }) };
    const last = zigzag.findLastIndex((i) => levels[i] !== 0);
    const sum = levels.filter((v) => v === 0).length;
    const largest = (list) => Math.max(...list.map(Math.abs));
    return [
      [pixel, plain, `The first pixel has red ${pixels[0][0]}, green ${pixels[0][1]} and blue ${pixels[0][2]}. Its value is ${FORMULAS[c](...pixels[0])} = ${round(centered[0] + 128)}.`],
      [plain, shifted, "Subtract 128, so that the numbers lie around zero."],
      [shifted, waves, `The cosine transform says how much of each pattern is in the block. The first number, ${round(coefficients[0])}, is 8 times the average. The numbers on the lower right belong to fine patterns.`],
      [divide, rounded, `Divide by a step and round. This is the only place where something gets lost: ${sum} of 64 numbers become zero. The first one is ${round(coefficients[0])} ÷ ${table[0]} ≈ ${round(levels[0])}.`],
      [rounded, { ...rounded, name: "Order of the zigzag", path: last }, last >= 0
        ? `Read the numbers in a zigzag, from smooth to fine patterns. After number ${last + 1} only zeros follow, and one short code says so.`
        : "Read the numbers in a zigzag, from smooth to fine patterns. Here, all of them are zero."],
      [{ ...rounded, path: last }, times, `Write each number with the zeros before it. Frequent pairs get a short Huffman code (blue), then come the bits of the number itself (orange). The first number is stored as the change from the block before: ${round(levels[0])} − ${before < 0 ? `(${minus(before)})` : before} = ${round(levels[0] - before)}. To read the file, first multiply by the steps again.`],
      [plain, back, `Add up the patterns and add 128. No pixel is more than ${digits(largest(restored.map((v, i) => v - centered[i])), 2)} away from its old value.`],
    ];
  }

  const signed = (v, limit) => rgb(diverging(Math.sign(v) * Math.sqrt(Math.min(1, Math.abs(v) / limit))));

  function drawGrid(view, { cell, path }) {
    view.clear();
    const c = view.context;
    const size = Math.floor((Math.min(view.width, view.height) - 8) / 8);
    const [x0, y0] = [(view.width - 8 * size) / 2, (view.height - 8 * size) / 2];
    c.textAlign = "center";
    c.textBaseline = "middle";
    for (let i = 0; i < 64; i++) {
      const { fill, text, small } = cell(i);
      const [x, y] = [x0 + (i % 8) * size, y0 + Math.floor(i / 8) * size];
      c.fillStyle = `rgb(${fill})`;
      c.fillRect(x, y, size - 1, size - 1);
      // A dark or a light number, whichever is easier to read on this color.
      c.fillStyle = 0.299 * fill[0] + 0.587 * fill[1] + 0.114 * fill[2] > 140 ? "#16181d" : "#ffffff";
      const middle = [x + (size - 1) / 2, y + (size - 1) / 2];
      c.font = `${Math.min(13, size * 0.42)}px system-ui, sans-serif`;
      c.fillText(text, middle[0], middle[1] - (small ? size * 0.17 : -0.5));
      if (!small) continue;
      c.font = `${Math.min(10, size * 0.32)}px system-ui, sans-serif`;
      c.fillText(small, middle[0], middle[1] + size * 0.25);
    }
    if (path == null) return;
    c.strokeStyle = colors.s2;
    c.lineWidth = 2;
    c.beginPath();
    for (const i of zigzag.slice(0, path + 1)) c.lineTo(x0 + ((i % 8) + 0.5) * size, y0 + (Math.floor(i / 8) + 0.86) * size);
    c.stroke();
  }

  function drawPicture() {
    picture.clear();
    frame = image.fit(picture);
    const c = picture.context;
    const size = 8 * frame.scale;
    const [x, y] = [frame.x + place[0] * size, frame.y + place[1] * size];
    for (const [color, width] of [["#000000", 5], ["#ffffff", 2]]) {
      c.strokeStyle = color;
      c.lineWidth = width;
      c.strokeRect(x - 1, y - 1, size + 2, size + 2);
    }
  }

  function choose(column, row) {
    const next = [Math.max(0, Math.min(COLUMNS - 1, column)), Math.max(0, Math.min(ROWS - 1, row))];
    if (next[0] === place[0] && next[1] === place[1]) return;
    place = next;
    compute();
  }
  const pick = (e) => {
    const box = picture.canvas.getBoundingClientRect();
    choose(Math.floor((e.clientX - box.left - frame.x) / frame.scale / 8), Math.floor((e.clientY - box.top - frame.y) / frame.scale / 8));
  };
  picture.canvas.tabIndex = 0;
  picture.canvas.addEventListener("pointerdown", (e) => {
    picture.canvas.setPointerCapture(e.pointerId);
    pick(e);
  });
  picture.canvas.addEventListener("pointermove", (e) => e.buttons && pick(e));
  picture.canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!step) return;
    e.preventDefault();
    choose(place[0] + step[0], place[1] + step[1]);
  });

  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !picture.dirty && !grids.some((g) => g.dirty)) return;
      drawPicture();
      const [before, after, text] = scenes()[steps.step];
      [before, after].forEach((scene, i) => {
        titles[i].textContent = scene.name;
        drawGrid(grids[i], scene);
        grids[i].dirty = false;
      });
      say(text);
      dirty = picture.dirty = false;
    },
  };
}
