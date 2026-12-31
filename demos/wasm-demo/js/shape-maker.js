// What both demos about models that make shapes share: the weights, the map of codes, and the mesh.

import { unpack } from "./mesh.js";
import { h } from "./ui.js";
import { colors, fade } from "./view.js";

/** Half of the size of the map of codes. */
export const REACH = 1.6;
/** How to look at a shape. */
export const LOOK = { target: [0, -0.02, 0], fit: [1.05, 1.0], yaw: 0.6, pitch: 0.35 };
export const WORDS = ["Ball", "Box", "Can", "Ring", "Chair"];
const NAMES = ["s1", "s2", "s3", "word-4", "word-5"];

const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();
/** One color for each word. */
export const paints = () => NAMES.map((name) => colors[name] ?? css(name));

export const keys = () =>
  h("ul", { class: "legend" }, ...WORDS.map((word, i) => h("li", {}, h("i", { style: `background: var(--${NAMES[i]})` }), word)));

let file = null;
/** The weights that were learned in advance. */
export function weights() {
  file ??= fetch(new URL("../mesh-generation/weights.bin", import.meta.url)).then(async (answer) => {
    if (!answer.ok) throw new Error(`the weights could not be loaded (${answer.status})`);
    return new Uint8Array(await answer.arrayBuffer());
  });
  return file;
}

/** The codes of all examples as dots, in the color of their word. `only` fades the other words out. */
export function drawCodes(view, codes, only = null) {
  const paint = paints();
  const each = codes.length / 2 / WORDS.length;
  for (const s of [-2, -1, 0, 1, 2]) {
    view.line([-REACH, s, 0], [REACH, s, 0], colors.line, s ? 0.6 : 1);
    view.line([s, -REACH, 0], [s, REACH, 0], colors.line, s ? 0.6 : 1);
  }
  for (let i = 0; i < codes.length / 2; i++) {
    const word = Math.floor(i / each);
    view.dot([codes[2 * i], codes[2 * i + 1], 0], 4.5, only === null || only === word ? paint[word] : fade(paint[word], 0.2), { lift: 1 });
  }
}

/** The word whose example has the nearest code, and the number of that example. */
export function nearest(codes, [x, y]) {
  let best = 0;
  let least = Infinity;
  for (let i = 0; i < codes.length / 2; i++) {
    const far = Math.hypot(codes[2 * i] - x, codes[2 * i + 1] - y);
    if (far < least) [best, least] = [i, far];
  }
  return { word: Math.floor(best / (codes.length / 2 / WORDS.length)), example: best };
}

/** Draws triangles into a `View`. */
export function drawMesh(view, mesh, color, edges = false) {
  view.clear();
  if (mesh) view.mesh(mesh.points, mesh.triangles, color, { edges });
  view.flush();
}

/** Asks the network for a grid of distances and turns it into triangles. */
export function decode(maker, [x, y], cells) {
  const start = performance.now();
  const asked = maker.decode(x, y, cells);
  const between = performance.now();
  const mesh = unpack(maker.mesh());
  return { asked, mesh, network: between - start, cubes: performance.now() - between };
}
