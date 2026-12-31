// The three ways to open a crack, each alone and mixed. The field around the tip comes from Rust.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const MODES = [
  { name: "Mode I: opening", say: "The sides move apart. A log under an axe, or an opened bag of chips." },
  { name: "Mode II: sliding", say: "The sides slide along the crack. Two plates of the earth in an earthquake." },
  { name: "Mode III: tearing", say: "One side goes to the front, the other to the back. A sheet of paper that you tear." },
];
/** Half of the block: along the crack, across it, and its thickness. */
const [LONG, TALL, THICK] = [1.15, 0.92, 0.3];
/** Lines of the grid, closer together at the tip. */
const ALONG = [-1.15, -0.95, -0.75, -0.56, -0.4, -0.26, -0.15, -0.07, 0, 0.07, 0.15, 0.26, 0.4, 0.56, 0.75, 0.95, 1.15];
const ACROSS = [0, 0.06, 0.14, 0.25, 0.4, 0.6, 0.92];
/** A material of a soft unit, so that the shifts are visible: the intensity at which the crack runs, and Poisson's ratio. */
const [FULL, POISSON] = [0.13, 0.3];

/** A grid with each of its cells cut into `parts` along both sides. */
function grid(parts) {
  const cut = (lines) => lines.slice(1).reduce((all, x, i) => [...all, ...Array.from({ length: parts }, (_, k) => lines[i] + ((x - lines[i]) * (k + 1)) / parts)], [lines[0]]);
  const [along, across] = [cut(ALONG), cut(ACROSS)];
  // The upper side at first, and then the lower one. A row on y = −0 is the lower side of the crack.
  const nodes = [1, -1].map((side) => across.map((y) => along.map((x) => [x, side * y])));
  const points = Float64Array.from(nodes.flat(2).flatMap(([x, y]) => [Math.hypot(x, y), Math.atan2(y, x)]));
  return { nodes, points, row: along.length, high: across.length, tip: parts * ALONG.indexOf(0), push: 4 * parts };
}

/** Draws a block whose crack is loaded by three intensities, compared with the one at which it runs. */
function block(view, { nodes, points, row, high, tip, push }, crackField, loads, turn = null) {
  const field = crackField(Float64Array.from(loads, (k) => k * FULL), 1, POISSON, points);
  view.clear();
  nodes.forEach((rows, half) => {
    const at = (j, i, z) => {
      const k = 4 * ((half * high + j) * row + i);
      const [x, y] = rows[j][i];
      return [x + field[k], y + field[k + 1], z + field[k + 2]];
    };
    const heat = (j, i) => Math.min(1, field[4 * ((half * high + j) * row + i) + 3] / (1.5 * FULL));
    const paint = (t, dark = 0) => mix(mix(mix(colors.shape, colors.s2, Math.min(1, 1.5 * t)), colors.low, Math.max(0, 2.5 * t - 1.5)), "#000000", dark);
    const face = (points, color, flip, lift = 0) => view.polygon(flip ? points.reverse() : points, { fill: color, stroke: color, width: 0.7, cull: true, lift });
    const lower = half === 1;
    for (let j = 0; j + 1 < rows.length; j++) {
      for (let i = 0; i + 1 < row; i++) {
        // The middle of the cell, because the stress has no limit at the tip itself.
        const t = (heat(j, i) + heat(j + 1, i) + heat(j, i + 1) + heat(j + 1, i + 1)) / 4;
        for (const [z, back] of [[THICK, false], [-THICK, true]]) face([at(j, i, z), at(j, i + 1, z), at(j + 1, i + 1, z), at(j + 1, i, z)], paint(t), back !== lower);
      }
    }
    // Sides: a strip between the front and the back.
    const strip = (p, q, dark, flip, lift = 0) => face([at(...p, THICK), at(...q, THICK), at(...q, -THICK), at(...p, -THICK)], paint((heat(...p) + heat(...q)) / 2, dark), flip, lift);
    const last = rows.length - 1;
    for (let i = 0; i + 1 < row; i++) {
      strip([last, i], [last, i + 1], lower ? 0.3 : -0, lower);
      if (i < tip) strip([0, i], [0, i + 1], 0.24, !lower, 0.02);
    }
    for (let j = 0; j < last; j++) {
      strip([j, 0], [j + 1, 0], 0.16, lower);
      strip([j, row - 1], [j + 1, row - 1], 0.16, !lower);
    }
    // The edge of the crack, so that it is also visible without a load.
    for (let i = 0; i < tip; i++) view.line(at(0, i, THICK), at(0, i + 1, THICK), colors.ink, 1.6, { lift: 0.1 });
    // The push on this half: II along the crack, I across it, and III to the front.
    const sign = lower ? -1 : 1;
    const [one, two, three] = loads;
    const size = Math.hypot(one, two, three);
    if (size > 0.03) {
      const way = [two, one, three].map((v) => 0.62 * sign * v);
      const from = at(last, push, 0);
      if (one >= 0) view.arrow([from[0], from[1] + 0.03 * sign, from[2]], way, colors.low, 4.5, 4);
    }
  });
  if (turn !== null) {
    const angle = (turn * Math.PI) / 180;
    const end = [0.62 * Math.cos(angle), 0.62 * Math.sin(angle)];
    view.line([0, 0, THICK], [...end, THICK], colors.ink, 2.5, { dash: [6, 5], lift: 5 });
  }
  view.flush();
}

const look = { target: [0, 0, 0], fit: [1.95, 1.62], yaw: 0.55, pitch: 0.42 };

export function mount(root, { crackField, crackRun }) {
  const row = h("div", { class: "columns" });
  root.append(row);
  const views = MODES.map(({ name, say }) => {
    const place = h("div", {}, h("h3", {}, name));
    row.append(place);
    const view = new View(stage(place, `A block with a crack, ${name}`, "small grab"), look);
    place.append(h("p", { class: "caption" }, say));
    return view;
  });
  root.append(h("h3", {}, "Mix them"));
  const mixed = new View(stage(root, "A block with a crack under a mixed load, and the way that the crack takes", "grab"), look);
  legend(root, [["shape", "Little stress"], ["s2", "Much stress"], ["low", "Load, and most stress"], ["ink", "Way of the crack"]]);
  const say = caption(root);
  const bar = controls(root);
  const format = (v) => `${v} %`;
  const change = () => (mixed.dirty = true);
  const sliders = [["Opening", 60], ["Sliding", 45], ["Tearing", 0]].map(([name, value]) => bar.slider(name, { min: name === "Opening" ? 0 : -120, max: 120, step: 5, value, format }, change));
  const numbers = readouts(root, { energy: "Energy set free, compared with its cost", turn: "The crack turns by", runs: "The crack" });
  const [coarse, fine] = [grid(2), grid(3)];
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let time = 0;

  function drawMix() {
    mixed.dirty = false;
    const loads = sliders.map((s) => s.value / 100);
    const none = loads.every((v) => v === 0);
    // The cost of a crack is what pure opening sets free at 100 %.
    const cost = crackRun(new Float64Array([FULL, 0, 0]), 1, POISSON)[0];
    const [free, turn] = crackRun(Float64Array.from(loads, (k) => k * FULL), 1, POISSON);
    const share = free / cost;
    block(mixed, fine, crackField, loads, none ? null : turn);
    numbers.set({ energy: share.toFixed(2), turn: `${Math.round(Math.abs(turn))}°`, runs: share >= 1 ? "runs" : "holds" });
    say(none ? "Without a load, nothing happens. Move a slider."
      : share < 1 ? "The stress is high at the tip, but a longer crack would set free less energy than its new sides cost. So it holds."
        : Math.abs(turn) > 8 ? "The crack runs, and it turns to where it only gets pulled open. This is why cracks from an earthquake often leave the fault at an angle."
          : "The crack runs straight on.");
  }

  return {
    redraw: change,
    frame(dt) {
      time += dt;
      views.forEach((view, k) => {
        const load = still ? 0.9 : 0.5 - 0.5 * Math.cos(1.7 * time - 0.9 * k);
        block(view, coarse, crackField, [0, 1, 2].map((i) => (i === k ? load : 0)));
      });
      if (mixed.dirty) drawMix();
    },
  };
}
