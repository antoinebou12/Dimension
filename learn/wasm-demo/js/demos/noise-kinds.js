// Eight kinds of noise as large pictures, with a cut through the heights.

import { View, colors } from "../view.js";
import { Pixels } from "../pixels.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, h, stage } from "../ui.js";
import { landColor } from "../land.js";

const KINDS = {
  layers: ["Layers", "Several Perlin noises on top of each other. Each one is twice as fine as the one before, and weaker. This is where most clouds and mountains in games come from."],
  ridges: ["Ridges", "Wherever a layer goes through zero, it gets folded over. The folds are sharp, like the ridges of mountains."],
  warped: ["Warped", "Noise moves the places where other noise is read. The picture looks as if somebody had stirred it."],
  cells: ["Cells", "Each square of the grid holds one random point, and the brightness is the distance to the closest one. Steven Worley, 1996."],
  cracks: ["Cracks", "How much farther away is the second closest point? In the middle between two points the answer is zero, and that draws the dark lines."],
  perlin: ["Perlin", "Each corner of the grid gets a random slope, and the height at the corner is zero. So the hills and valleys lie between the corners."],
  simplex: ["Simplex", "Random slopes again, but on a grid of triangles. Only three corners count for each place instead of four, and the grid is harder to notice."],
  value: ["Random heights", "Each corner of the grid gets a random height, and the places between are a smooth mix. Turn on the grid: the brightest and darkest spots are always at a corner."],
};
const LAYERED = ["layers", "ridges", "warped"];
/** Pixels of the page for each pixel of the noise. */
const COARSE = 2;

export function mount(root, { noisePicture }) {
  const kind = choice(root, "Kind of noise", Object.entries(KINDS).map(([id, [name]]) => [id, name]), "layers", () => change());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A picture of noise with a line across. Move the line with the pointer or with the arrow keys.", "tall");
  canvas.tabIndex = 0;
  canvas.style.cursor = "ns-resize";
  const say = caption(right);
  const chart = lineChart(right, { title: "Heights along the line", x: "Place", y: "Height", height: 170 });
  const bar = controls(right);
  const squares = bar.slider("Squares of the grid", { min: 2, max: 24, value: 6, format: (v) => `${v} across` }, () => change());
  const layers = bar.slider("Layers", { min: 1, max: 8, value: 6 }, () => change());
  const gain = bar.slider("Strength of the next layer", { min: 0.2, max: 0.9, step: 0.05, value: 0.5, format: (v) => `× ${v}` }, () => change());
  const warp = bar.slider("How far to push", { min: 0, max: 4, step: 0.1, value: 1.8, format: (v) => `${v} squares` }, () => change());
  const palette = bar.select("Colors", [["land", "Land"], ["gray", "Gray"]], "land", () => (dirty = true));
  const grid = bar.toggle("Show the grid", false, () => (dirty = true));
  bar.button("Another one", () => {
    seed += 1;
    change();
  });
  const view = new View(canvas, { flat: true });
  let seed = 4;
  let pixels = null;
  let heights = null;
  /** Height of the line as a share of the picture. */
  let cut = 0.5;
  let changed = true;
  let dirty = true;

  function change() {
    changed = dirty = true;
    const layered = LAYERED.includes(kind.value);
    layers.input.parentElement.hidden = gain.input.parentElement.hidden = !layered;
    warp.input.parentElement.hidden = kind.value !== "warped";
    say(KINDS[kind.value][1]);
  }

  const moveCut = (y) => {
    cut = Math.max(0, Math.min(1, y));
    dirty = true;
  };
  const follow = (e) => {
    const box = canvas.getBoundingClientRect();
    moveCut((e.clientY - box.top) / box.height);
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    follow(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (e.pointerType === "mouse" || canvas.hasPointerCapture(e.pointerId)) follow(e);
  });
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowUp: -0.03, ArrowDown: 0.03 }[e.key];
    if (!by) return;
    e.preventDefault();
    moveCut(cut + by);
  });

  function draw() {
    const [w, high] = [Math.round(view.width / COARSE), Math.round(view.height / COARSE)];
    if (changed || pixels?.width !== w || pixels.height !== high) {
      heights = noisePicture(kind.value, w, high, squares.value, seed, layers.value, gain.value, warp.value);
      pixels = new Pixels(w, high);
      changed = false;
    }
    const gray = palette.value === "gray";
    pixels.paint((i) => (gray ? Array(3).fill(Math.round(255 * heights[i])) : landColor(heights[i])));
    const c = view.context;
    view.clear();
    pixels.draw(c, 0, 0, view.width, view.height, { smooth: true });
    if (grid.checked) {
      const side = view.width / squares.value;
      c.beginPath();
      for (let x = side; x < view.width; x += side) c.rect(x, -9, 0, view.height + 18);
      for (let y = side; y < view.height; y += side) c.rect(-9, y, view.width + 18, 0);
      c.strokeStyle = "rgba(255, 255, 255, 0.75)";
      c.lineWidth = 1;
      c.stroke();
    }
    const row = Math.min(high - 1, Math.floor(cut * high));
    for (const [color, width] of [["#000000", 5], [colors.s2, 2.5]]) {
      c.beginPath();
      c.moveTo(0, (row + 0.5) * COARSE);
      c.lineTo(view.width, (row + 0.5) * COARSE);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.stroke();
    }
    const points = Array.from({ length: w }, (_, i) => [((i + 0.5) / w) * squares.value, heights[row * w + i]]);
    chart.update({ series: [{ name: "Height", color: "s2", points }] });
  }

  change();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
