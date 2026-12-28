// Fourteen kinds of noise as large pictures, with a cut through the heights.

import { View, colors } from "../view.js";
import { Pixels } from "../pixels.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, h, stage } from "../ui.js";
import { PALETTES } from "../land.js";

const KINDS = {
  layers: ["Layers", "Several Perlin noises on top of each other. Each one is twice as fine as the one before, and weaker. This is where most clouds and mountains in games come from."],
  ridges: ["Ridges", "Wherever a layer goes through zero, it gets folded over. The folds are sharp, like the ridges of mountains."],
  warped: ["Warped", "Noise moves the places where other noise is read. The picture looks as if somebody had stirred it."],
  billows: ["Billows", "Folded like the ridges, but upside down. What is left are round lumps with sharp valleys between them, like clouds or cauliflower."],
  marble: ["Marble", "Straight waves of bright and dark, pushed around by billows. Ken Perlin made a famous marble vase with this in 1985. Set the push to 0 to see the waves alone."],
  wood: ["Wood", "Rings around the middle of a trunk, cut lengthwise and pushed around a little. Each ring gets slowly darker and then suddenly bright again."],
  cells: ["Cells", "Each square of the grid holds one random point, and the brightness is the distance to the closest one. Steven Worley, 1996."],
  cracks: ["Cracks", "How much farther away is the second closest point? In the middle between two points the answer is zero, and that draws the dark lines."],
  blocks: ["Blocks", "The same as the cracks, with another kind of distance: only the larger one of both directions counts. All borders run straight or at 45 degrees."],
  stripes: ["Stripes", "Many small pieces of a wave at random places. They all go in about the same direction. Mix the directions to turn the stripes into bubbles. This is Gabor noise, from 2009."],
  "voronoi-smooth": ["Smooth Voronoi", "Exponential soft-min blending over cell distances removes the sharp creases of classic Voronoi so organic bumps and skin stay differentiable."],
  caustics: ["Caustics", "Dual offset Worley distances raised to a sharp power create bright shimmering webs like sunlight refracted onto a pool floor."],
  curl: ["Curl speed", "Magnitude of the divergence-free 2D curl vector derived from finite differences of Perlin noise. Ideal for flow masks and flame streaks."],
  alligator: ["Alligator", "Layered F2 minus F1 cellular ridges, a classic VFX noise for rugged bark, weathered stone, and cracked rock height maps."],
  hex: ["Hex cells", "Hexagonal lattice edge distance with per-cell hash variation, great for sci-fi armor plates, scales, and masonry tiles."],
  tileable: ["Tileable fBm", "Periodic gradient noise whose corner hashes wrap modulo 4 in both axes. Zero seams across repeating game textures and POM height maps."],
  perlin: ["Perlin", "Each corner of the grid gets a random slope, and the height at the corner is zero. So the hills and valleys lie between the corners."],
  simplex: ["Simplex", "Random slopes again, but on a grid of triangles. Only three corners count for each place instead of four, and the grid is harder to notice."],
  value: ["Random heights", "Each corner of the grid gets a random height, and the places between are a smooth mix. Turn on the grid: the brightest and darkest spots are always at a corner."],
  snow: ["TV snow", "Pure chance. Every tiny square gets a number of its own, and neighbors have nothing in common. Look at the chart: there is no hill, only jumps."],
};
const LAYERED = ["layers", "ridges", "warped", "billows", "marble", "wood", "alligator", "tileable"];
/** How far to push at first. */
const PUSHED = { warped: 1.8, marble: 0.9, wood: 0.7, "voronoi-smooth": 1.2 };
/** Colors that suit a kind. All others look like land. */
const SUITS = { marble: "stone", wood: "wood", billows: "sky", blocks: "gray", stripes: "gray", snow: "gray", caustics: "sky", curl: "gray", alligator: "stone", hex: "gray", tileable: "land" };
/** Pixels of the page for each pixel of the noise. */
const COARSE = 2;

export function mount(root, { noisePicture }) {
  const kind = choice(root, "Kind of noise", Object.entries(KINDS).map(([id, [name]]) => [id, name]), "layers", () => pick());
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
  const mixed = bar.slider("Mix of directions", { min: 0, max: 100, step: 5, value: 15, format: (v) => `${v} %` }, () => change());
  const palette = bar.select("Colors", Object.entries(PALETTES).map(([id, [name]]) => [id, name]), "land", () => (dirty = true));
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

  /** After a click on a kind: the push and the colors that suit it. */
  function pick() {
    if (kind.value in PUSHED) warp.value = PUSHED[kind.value];
    palette.value = SUITS[kind.value] ?? "land";
    change();
  }

  function change() {
    changed = dirty = true;
    const layered = LAYERED.includes(kind.value);
    layers.input.parentElement.hidden = gain.input.parentElement.hidden = !layered;
    warp.input.parentElement.hidden = !(kind.value in PUSHED);
    mixed.input.parentElement.hidden = kind.value !== "stripes";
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
      heights = noisePicture(kind.value, w, high, squares.value, seed, layers.value, gain.value, kind.value === "stripes" ? mixed.value / 100 : warp.value);
      pixels = new Pixels(w, high);
      changed = false;
    }
    const [, color] = PALETTES[palette.value];
    pixels.paint((i) => color(heights[i]));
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
