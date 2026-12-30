/** A picture, rebuilt from its first singular values. The pictures are drawn here by code. */
import { View, colors, fade, mix, rgb } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { choice, controls, h, readouts, stage } from "../../demos/js/ui.js";

const SIZE = 96;

/** Draws with a 2D context on a square of 96 × 96 pixels and returns gray values from 0 to 1. */
function draw(paint) {
  const canvas = h("canvas", { width: SIZE, height: SIZE });
  const c = canvas.getContext("2d", { willReadFrequently: true });
  paint(c);
  const { data } = c.getImageData(0, 0, SIZE, SIZE);
  return Float64Array.from({ length: SIZE * SIZE }, (_, i) => (0.3 * data[4 * i] + 0.59 * data[4 * i + 1] + 0.11 * data[4 * i + 2]) / 255);
}

const gray = (v) => `rgb(${v}, ${v}, ${v})`;

function shape(c, tone, points) {
  c.fillStyle = gray(tone);
  c.beginPath();
  points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.fill();
}

function ball(c, tone, x, y, r) {
  c.fillStyle = gray(tone);
  c.beginPath();
  c.arc(x, y, r, 0, 7);
  c.fill();
}

function landscape(c) {
  const sky = c.createLinearGradient(0, 0, 0, 62);
  sky.addColorStop(0, gray(120));
  sky.addColorStop(1, gray(225));
  c.fillStyle = sky;
  c.fillRect(0, 0, SIZE, SIZE);
  ball(c, 255, 70, 20, 9);
  shape(c, 95, [[0, 62], [22, 26], [44, 62]]);
  shape(c, 240, [[22, 26], [16.5, 35], [20, 33], [23, 36], [27.5, 35]]);
  shape(c, 125, [[30, 62], [54, 36], [80, 62]]);
  shape(c, 70, [[0, 60], [SIZE, 60], [SIZE, SIZE], [0, SIZE]]);
  // A lake with light on it.
  c.fillStyle = gray(150);
  c.beginPath();
  c.ellipse(66, 78, 26, 9, 0, 0, 7);
  c.fill();
  c.fillStyle = gray(215);
  for (const [x, y, w] of [[56, 74, 18], [62, 78, 20], [54, 82, 14]]) c.fillRect(x, y, w, 1.4);
  // A house and a tree.
  c.fillStyle = gray(205);
  c.fillRect(12, 62, 20, 15);
  shape(c, 30, [[9, 63], [22, 51], [35, 63]]);
  c.fillStyle = gray(40);
  c.fillRect(19, 68, 6, 9);
  c.fillRect(41, 60, 3, 17);
  ball(c, 25, 42.5, 54, 8);
}

function letters(c) {
  c.fillStyle = gray(235);
  c.fillRect(0, 0, SIZE, SIZE);
  c.fillStyle = gray(25);
  c.textAlign = "center";
  c.font = "700 40px system-ui, sans-serif";
  c.fillText("UΣV", 48, 45);
  c.font = "700 25px system-ui, sans-serif";
  c.fillText("layer", 48, 78);
}

/** Bands across and along. The gray value is a number of the column plus one of the row. */
function weave(c) {
  const pixels = c.createImageData(SIZE, SIZE);
  const band = (i) => (i % 24 < 9 ? 60 : 0) + (i % 24 > 14 && i % 24 < 18 ? 35 : 0);
  for (let i = 0; i < SIZE * SIZE; i++) {
    const tone = 215 - band(i % SIZE) - band(Math.floor(i / SIZE));
    pixels.data.set([tone, tone, tone, 255], 4 * i);
  }
  c.putImageData(pixels, 0, 0);
}

const PICTURES = {
  land: { name: "Landscape", make: () => draw(landscape), k: 8, about: "The large, straight shapes come first. Slanted edges such as the mountains need many layers." },
  weave: { name: "Plaid", make: () => draw(weave), k: 2, about: "Every pixel is a number of its column plus a number of its row. Such a picture has rank 2, so two layers are enough, however large it is." },
  letters: { name: "Letters", make: () => draw(letters), k: 10, about: "Straight strokes come early. Round and slanted ones need more layers." },
  noise: {
    name: "Noise", k: 20, about: "Noise has no structure that rows or columns share. All layers matter almost the same, so nothing can be left out.",
    make: (lib) => Float64Array.from(lib.normalPoints(SIZE, SIZE, 3), (x) => Math.max(0, Math.min(1, 0.5 + 0.2 * x))),
  },
};

export function layers(root, lib) {
  let [id, k, all, sigma, original] = ["land", PICTURES.land.k, null, [], []];
  choice(root, "Picture", Object.entries(PICTURES).map(([key, p]) => [key, p.name]), id, (key) => {
    id = key;
    load();
  });
  const row = h("div", { class: "layer-row" });
  root.append(row);
  const screen = (about) => {
    const canvas = h("canvas", { width: SIZE, height: SIZE, role: "img", "aria-label": about });
    const label = h("figcaption", {}, about);
    row.append(h("figure", {}, canvas, label));
    return { c: canvas.getContext("2d"), label };
  };
  const [before, sum, alone] = [screen("Original"), screen("Sum of the layers"), screen("One layer")];
  const chart = h("figure", { class: "sigma-chart" });
  row.append(chart);
  const view = new View(stage(chart, "Bar chart of the singular values, the largest first. The ones in use are blue."), { flat: true });
  chart.append(h("figcaption", {}, "Singular values. Each line down is ten times smaller."));
  const bar = h("div", { class: "lab-bar layer-bar" });
  root.append(bar);
  const slider = controls(bar).slider("Layers k", { min: 1, max: SIZE, value: k }, (value) => {
    k = value;
    show();
  });
  const facts = readouts(bar, { stored: "Numbers to store", share: "Of the original", error: "Error that is left" });
  const say = h("p", { class: "caption" });
  root.append(say);

  function load() {
    all?.free();
    original = PICTURES[id].make(lib);
    all = new lib.WasmLayers(SIZE, SIZE, original);
    sigma = all.sigma();
    k = slider.value = PICTURES[id].k;
    say.textContent = PICTURES[id].about;
    show();
  }

  /** Writes one color per value into a small canvas. */
  function put({ c }, values, tone) {
    const pixels = c.createImageData(SIZE, SIZE);
    for (let i = 0; i < values.length; i++) pixels.data.set([...tone(values[i]), 255], 4 * i);
    c.putImageData(pixels, 0, 0);
  }

  function show() {
    const light = (v) => Array(3).fill(Math.round(255 * Math.max(0, Math.min(1, v))));
    const [now, less] = [all.sum(k), all.sum(k - 1)];
    put(before, original, light);
    put(sum, now, light);
    const layer = now.map((x, i) => x - less[i]);
    const most = layer.reduce((m, x) => Math.max(m, Math.abs(x)), 1e-9);
    // White is zero, one color adds light and the other one takes it away.
    put(alone, layer, (v) => rgb(mix(colors.mid, v < 0 ? colors.low : colors.high, Math.abs(v) / most)));
    sum.label.textContent = k === 1 ? "The first layer" : `Sum of the first ${k} layers`;
    alone.label.textContent = `Layer ${k} alone: blue adds light, red takes it away`;
    const energy = (from) => Math.sqrt(sigma.subarray(from).reduce((s, x) => s + x * x, 0));
    const numbers = k * (2 * SIZE + 1);
    facts.set({
      stored: `${k} · (${SIZE} + ${SIZE} + 1) = ${numbers.toLocaleString("en")}`,
      share: `${Math.round((100 * numbers) / SIZE ** 2)} %`,
      error: `${((100 * energy(k)) / energy(0)).toFixed(1)} %`,
    });
    bars();
  }

  function bars() {
    view.dirty = false;
    view.clear();
    const [low, high] = [-4, 0];
    const plot = new Plot(view, { x: [0.4, SIZE + 0.6], y: [low, high], box: [44, 12, -8, -24] });
    const sign = { 0: "σ₁", [-1]: "1/10", [-2]: "1/100", [-3]: "1/10³", [-4]: "" };
    plot.axes({ xs: [1, 24, 48, 72, 96], ys: [-4, -3, -2, -1, 0], formatY: (v) => sign[v] });
    sigma.forEach((x, i) => {
      const height = Math.max(low, Math.log10(Math.max(x / sigma[0], 1e-9)));
      if (height > low) plot.bar(i + 0.62, i + 1.38, low, height, i < k ? colors.s1 : fade(colors.muted, 0.45));
    });
  }

  load();
  return {
    frame() {
      if (view.dirty) bars();
    },
    redraw: show,
  };
}
