// From a word to a mesh: noise, steps along a flow, a code, distances on a grid, and triangles.

import { iconButton } from "../icons.js";
import { count } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { LOOK, REACH, WORDS, decode, drawCodes, drawMesh, nearest, paints, weights } from "../shape-maker.js";
import { caption, choice, controls, h, player, readouts, stage } from "../ui.js";
import { View, colors, fade, rgb } from "../view.js";

/** Random points besides the chosen one. */
const CROWD = 160;

export function mount(root, { ShapeMaker }) {
  const word = choice(root, "Word", WORDS.map((name, i) => [String(i), name]), "4", () => start());
  const row = h("div", { class: "triple" });
  root.append(row);
  const box = (title, about, options) => {
    const part = h("div", {}, h("h3", {}, title));
    row.append(part);
    return new View(stage(part, about, "square"), options);
  };
  const map = box("1. From noise to a code", "Random points move to the codes that belong to the word", { flat: true, fit: [REACH, REACH] });
  const cut = box("2. From the code to distances", "A slice through the distances that the network answers", { flat: true });
  const solid = box("3. From distances to triangles", "The mesh. Drag to turn it.", LOOK);
  const run = player(root, { label: "Step of the flow", interval: 0.12, onChange: () => (changed = true) });
  const say = caption(root);
  const bar = controls(root);
  const steps = bar.slider("Steps", { min: 0, max: 5, value: 4, format: (v) => String(2 ** v) }, () => start());
  const cells = bar.slider("Cells along each side", { min: 8, max: 48, step: 4, value: 32 }, () => (changed = true));
  const lines = bar.toggle("Show the triangles", false, () => (solid.dirty = true));
  iconButton(bar, "dice", "Other noise", () => {
    seed = noise();
    start();
  });
  const numbers = readouts(root, { code: "Code", like: "Looks like", network: "Time of the network", cubes: "Time for the triangles", triangles: "Triangles" });

  let maker = null;
  let problem = null;
  let codes = [];
  let seed = [0.9, 0.7];
  let crowd = [];
  let way = [];
  let shape = null;
  let picture = null;
  let changed = true;

  weights().then((bytes) => {
    maker = new ShapeMaker(bytes);
    codes = maker.codes();
    start();
  }, (error) => (problem = error));

  /** Box and Muller: two normal random numbers from two even ones. */
  function noise() {
    const [far, turn] = [Math.sqrt(-2 * Math.log(1 - Math.random())), 2 * Math.PI * Math.random()];
    return [far * Math.cos(turn), far * Math.sin(turn)];
  }

  function start() {
    if (!maker) return;
    const follow = ([x, y]) => maker.generate(Number(word.value), x, y, 2 ** steps.value);
    way = follow(seed);
    if (!crowd.length) crowd = Array.from({ length: CROWD }, () => ({ from: noise() }));
    for (const point of crowd) point.way = follow(point.from);
    run.restart();
    run.setMax(2 ** steps.value);
    const text = {
      0: "With one big step, every point can only go in the average direction. The points gather in the middle of the group, and the shapes are all alike.",
      1: "With few steps, the points come close to the group, but not to its details.",
      2: "With few steps, the points come close to the group, but not to its details.",
    }[steps.value];
    say(text ?? "All points start as noise. In each step, the small network says for each one where to go, for this word and this time.");
    changed = true;
  }

  function drawMap() {
    const at = run.step;
    const paint = paints()[Number(word.value)];
    map.clear();
    drawCodes(map, codes, Number(word.value));
    for (const { way } of crowd) map.dot([way[2 * at], way[2 * at + 1], 0], 2.6, fade(paint, 0.55), { lift: 2 });
    for (let i = 0; i < at; i++) map.line([way[2 * i], way[2 * i + 1], 0], [way[2 * i + 2], way[2 * i + 3], 0], colors.ink, 2, { lift: 3 });
    const now = [way[2 * at], way[2 * at + 1], 0];
    map.dot(now, 9, colors.ink, { lift: 4 });
    map.dot(now, 6, paint, { lift: 5 });
    map.flush();
  }

  function drawCut() {
    const side = cells.value + 1;
    const values = maker.slice(Math.round(cells.value / 2));
    if (picture?.width !== side) picture = new Pixels(side, side);
    const [low, high, mid, ink] = [colors.low, colors.high, colors.mid, colors.ink].map(rgb);
    picture.paint((i) => {
      const d = values[i];
      const end = d < 0 ? low : high;
      const share = Math.min(1, 0.25 + Math.abs(d) / 0.35);
      const edge = Math.max(0, 1 - Math.abs(d) / (1.2 / side));
      return mid.map((m, k) => {
        const base = m + (end[k] - m) * share;
        return base + (ink[k] - base) * edge;
      });
    });
    cut.clear();
    picture.fit(cut);
  }

  return {
    redraw: () => (map.dirty = cut.dirty = solid.dirty = true),
    frame(dt) {
      if (problem) throw problem;
      if (!maker) return;
      run.tick(dt);
      if (changed) {
        changed = false;
        const code = [way[2 * run.step], way[2 * run.step + 1]];
        shape = decode(maker, code, cells.value);
        numbers.set({
          code: code.map((v) => v.toFixed(2)).join(", "),
          like: WORDS[nearest(codes, code).word],
          network: `${shape.network.toFixed(1)} ms`,
          cubes: `${shape.cubes.toFixed(1)} ms`,
          triangles: count(shape.mesh.triangles.length / 3),
        });
        map.dirty = cut.dirty = solid.dirty = true;
      }
      if (map.dirty) drawMap();
      if (cut.dirty) drawCut();
      if (solid.dirty) drawMesh(solid, shape.mesh, paints()[Number(word.value)], lines.checked);
      map.dirty = cut.dirty = solid.dirty = false;
    },
  };
}
