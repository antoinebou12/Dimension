// A small game tree. The search goes through it step by step, and leaves out what can not matter.

import { colors, fade, mix } from "../view.js";
import { caption, choice, controls, legend, player, readouts } from "../ui.js";
import { box, field, groups, letters, pointer, sheet, stroke } from "../flat.js";

const TREES = {
  16: { moves: 2, turns: 4, name: "2 moves, 4 turns", ends: [16, 5, 13, 7, 8, 12, 6, 9, 4, 11, 10, 3, 14, 15, 2, 1] },
  9: { moves: 3, turns: 2, name: "3 moves, 2 turns", ends: [3, 7, 4, 2, 9, 6, 8, 1, 5] },
};
const MOST = 20;
const [ENTER, READ, BETTER, , CUT] = [0, 1, 2, 3, 4];
const NOTHING = 2 ** 31 - 1;
const PLAYERS = ["Blue", "Orange"];

export function mount(root, { GameTree }) {
  const method = choice(root, "Search", [["skip", "Skip what does not matter"], ["all", "Read everything"]], "skip", () => search());
  const view = sheet(root, "A game tree with a triangle for each position and a number at each end. Drag a number to change it");
  view.canvas.classList.add("grab");
  legend(root, [["s1", "▲ Blue moves, wants the largest number"], ["s2", "▼ Orange moves, wants the smallest"], ["s3", "Best way so far"]]);
  const steps = player(root, { label: "Step", interval: 0.95, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { value: "Result with best play", read: "Numbers read", saved: "Skipped", least: "Fewest possible" });
  const bar = controls(root);
  const size = bar.select("Tree", Object.entries(TREES).map(([id, { name }]) => [id, name]).reverse(), "16", () => fill(TREES[size.value].ends));
  const ends = field(bar, "Numbers at the ends", { size: 34, max: 60, onInput: (text) => type(text) });
  bar.button("Best move first", () => sort(true));
  bar.button("Worst move first", () => sort(false));
  bar.button("Random numbers", () => fill(Array.from({ length: Number(size.value) }, () => Math.floor(Math.random() * (MOST + 1)))));

  let tree = null;
  let leaves = [];
  let film = [];
  let parts = [];
  let drag = null;
  let dirty = true;

  const shape = () => TREES[size.value];
  const positions = () => (leaves.length - 1) / (shape().moves - 1);
  const parent = (node) => Math.floor((node - 1) / shape().moves);
  const level = (node) => (node ? level(parent(node)) + 1 : 0);
  const mover = (node) => level(node) % 2;

  function fill(values, keep = false) {
    leaves = Array.from(values);
    ends.value = leaves.join(" ");
    search(keep);
  }

  function type(text) {
    const values = text.split(/[\s,;]+/).filter(Boolean).map(Number);
    if (values.length !== Number(size.value) || values.some((v) => !Number.isInteger(v) || v < 0 || v > MOST)) {
      return say(`Type ${size.value} whole numbers from 0 to ${MOST}. Now there are ${values.length}.`);
    }
    leaves = values;
    search();
  }

  function sort(bestFirst) {
    fill(tree.sorted(bestFirst));
  }

  function search(keep = false) {
    tree?.free();
    tree = new GameTree(shape().moves, Int32Array.from(leaves));
    film = groups(tree.search(method.value === "skip"), 5).map(([event, node, alpha, beta, value]) => ({ event, node, alpha, beta, value }));
    numbers.set({ least: `${tree.fewestReads} of ${leaves.length}` });
    if (!keep) steps.restart();
    steps.setMax(film.length);
    show();
  }

  /** What is known about each position after the steps so far. */
  function state() {
    const known = new Map();
    const skipped = new Set();
    const best = new Map();
    for (const [i, { event, node, value }] of film.slice(0, steps.step).entries()) {
      if (event === ENTER) known.set(node, null);
      if (event === READ) known.set(node, value);
      if (event === BETTER) {
        known.set(node, value);
        best.set(node, from(i));
      }
      if (event === CUT) for (let k = from(i - 1) + 1; k <= node * shape().moves + shape().moves; k++) skipped.add(k);
    }
    return { known, skipped, best };
  }

  /** The move whose result came back in step `i`. */
  function from(i) {
    const { node } = film[i];
    while (parent(film[--i].node) !== node || !film[i].node);
    return film[i].node;
  }

  function show() {
    const past = film.slice(0, steps.step);
    const read = past.filter(({ event }) => event === READ).length;
    const done = steps.step === film.length;
    numbers.set({
      read: `${read} of ${leaves.length}`,
      saved: done ? leaves.length - read : "–",
      value: done ? film.at(-1).value : "–",
    });
    say(explain(done));
    dirty = true;
  }

  function explain(done) {
    if (!steps.step) return "Blue moves first, then both take turns. The number at the end is what Blue gets. Which move should Blue make?";
    const { event, node, alpha, beta, value } = film[steps.step - 1];
    const first = mover(node) === 0;
    const [me, other] = first ? PLAYERS : [PLAYERS[1], PLAYERS[0]];
    const nothing = first ? alpha === -NOTHING - 1 : beta === NOTHING;
    if (done) {
      const read = film.filter((step) => step.event === READ).length;
      return `With the best moves of both, Blue gets ${value}. ${read < leaves.length ? `The search has read only ${read} of ${leaves.length} numbers, and the result is still exact.` : "The search has read every number."}`;
    }
    if (event === ENTER) return `${me} is to move here and wants the ${first ? "largest" : "smallest"} number. ${nothing ? "Look at the first move." : `Elsewhere, ${me} already has ${first ? alpha : beta} for sure.`}`;
    if (event === READ) return `If the game goes this way, it ends with ${value}.`;
    if (event === BETTER) return `${me} can get ${value} here. That is the best move of this position so far.`;
    if (event === CUT) {
      const limit = first ? beta : alpha;
      return `Stop here! ${me} already gets ${value} or ${first ? "more" : "less"} in this position. But ${other} has ${limit} for sure with an earlier choice, and will never let the game come here. The other moves do not matter.`;
    }
    return `This move does not help ${me}, who already has ${value} here.`;
  }

  function layout() {
    const { moves, turns } = shape();
    const [top, bottom] = [26, view.height - 84];
    const down = (bottom - top) / turns;
    const wide = Math.min(view.width - 12, 60 * leaves.length);
    const left = (view.width - wide) / 2;
    const at = new Map();
    for (let row = 0, start = 0, count = 1; row <= turns; row++, start += count, count *= moves) {
      for (let i = 0; i < count; i++) at.set(start + i, [left + ((i + 0.5) * wide) / count, top + row * down]);
    }
    return { at, down, cell: wide / leaves.length };
  }

  /** A line with all results. The part between alpha and beta can still change the result. */
  function range(c, alpha, beta) {
    const [left, right, y] = [58, view.width - 58, view.height - 30];
    const at = (v) => left + ((v + 0.5) / (MOST + 1)) * (right - left);
    const [low, high] = [alpha === -NOTHING - 1 ? -0.5 : alpha, beta === NOTHING ? MOST + 0.5 : beta];
    stroke(c, [[left, y], [right, y]], colors.line, 8);
    if (low < high) stroke(c, [[at(low), y], [at(high), y]], mix(colors.stage, colors.s3, 0.55), 8);
    letters(c, "0", left - 14, y, { color: colors.muted, size: 12 });
    letters(c, String(MOST), right + 16, y, { color: colors.muted, size: 12 });
    const near = Math.abs(at(low) - at(high)) < 110;
    const mark = (v, color, text, side) => {
      stroke(c, [[at(v), y - 9], [at(v), y + 9]], color, 3);
      letters(c, text, at(v) + (near ? 7 * side : 0), y - 20, { color, size: 12.5, align: near ? (side < 0 ? "right" : "left") : "center" });
    };
    const swap = low > high ? -1 : 1;
    if (alpha !== -NOTHING - 1) mark(alpha, colors.s1, `Blue has ${alpha}`, -swap);
    if (beta !== NOTHING) mark(beta, colors.s2, `Orange has ${beta}`, swap);
    const text = low < high ? "Only results in the green part still matter" : "Nothing in between: the other moves do not matter";
    letters(c, text, view.width / 2, y + 19, { color: colors["ink-2"], size: 12, weight: 500 });
  }

  function draw() {
    const c = view.context;
    const { known, skipped, best } = state();
    const now = steps.step ? film[steps.step - 1] : { event: ENTER, node: 0, alpha: -NOTHING - 1, beta: NOTHING };
    const { at, down, cell } = layout();
    const hidden = (node) => node > 0 && (skipped.has(node) || hidden(parent(node)));
    const path = new Set();
    for (let node = now.node; node > 0; node = parent(node)) path.add(node);
    // The best way from the root, as far as it is known.
    const way = new Set();
    for (let node = best.get(0); node !== undefined; node = best.get(node)) way.add(node);
    const start = positions();
    view.clear();
    parts = [];
    const size = Math.min(19, 0.34 * down, 0.8 * cell * 1.3);

    for (const [node, [x, y]] of at) {
      if (!node) continue;
      const [px, py] = at.get(parent(node));
      const off = hidden(node);
      const color = off ? fade(colors.muted, 0.25) : way.has(node) ? colors.s3 : path.has(node) ? colors.ink : known.has(node) ? colors.muted : fade(colors.muted, 0.6);
      stroke(c, [[px, py], [x, y]], color, way.has(node) ? 4 : path.has(node) ? 3 : 1.5, { dash: off ? [3, 5] : [] });
      if (skipped.has(node)) {
        // Scissors would be too small: a short red line across the way.
        const [mx, my] = [px + 0.5 * (x - px), py + 0.5 * (y - py)];
        const length = Math.hypot(x - px, y - py) || 1;
        const [nx, ny] = [(-(y - py) / length) * 8, ((x - px) / length) * 8];
        stroke(c, [[mx - nx, my - ny], [mx + nx, my + ny]], colors.bad, 3.5);
      }
    }
    for (const [node, [x, y]] of at) {
      const off = hidden(node);
      const value = known.get(node);
      if (node >= start) {
        const side = Math.min(34, cell - 3);
        const seen = known.has(node);
        box(c, x - side / 2, y - side / 2, side, side, {
          fill: seen ? (way.has(node) ? colors.s3 : mix(colors.stage, colors.shape, 0.55)) : colors.stage,
          stroke: off ? fade(colors.muted, 0.3) : node === now.node ? colors.ink : seen ? undefined : colors.muted,
          line: node === now.node ? 3 : 1.2,
        });
        letters(c, String(leaves[node - start]), x, y, { size: Math.min(15, 0.56 * side), color: way.has(node) ? "#fff" : off ? fade(colors.muted, 0.6) : colors.ink });
        parts.push({ index: node - start, x, y, reach: cell / 2 });
        continue;
      }
      const up = mover(node) === 0;
      const color = up ? colors.s1 : colors.s2;
      const h = size * (up ? -1 : 1);
      c.beginPath();
      c.moveTo(x, y + 1.05 * h);
      c.lineTo(x - 1.15 * size, y - 0.75 * h);
      c.lineTo(x + 1.15 * size, y - 0.75 * h);
      c.closePath();
      c.fillStyle = colors.stage;
      c.fill();
      c.fillStyle = off ? fade(color, 0.12) : known.has(node) ? color : fade(color, 0.3);
      c.fill();
      if (node === now.node) {
        c.strokeStyle = colors.ink;
        c.lineWidth = 3;
        c.lineJoin = "round";
        c.stroke();
      }
      if (value !== undefined && value !== null) letters(c, String(value), x, y - 0.2 * h, { color: "#fff", size: Math.min(15, 0.8 * size) });
    }
    if (method.value === "skip") range(c, now.alpha, now.beta);
  }

  const { canvas } = view;
  const change = (index, value) => {
    const next = Math.max(0, Math.min(MOST, value));
    if (leaves[index] === next) return;
    leaves[index] = next;
    fill(leaves, true);
    steps.go(film.length);
  };
  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = pointer(view, event);
    const part = parts.find((p) => Math.abs(p.x - x) <= p.reach && Math.abs(p.y - y) < 24);
    if (!part) return;
    canvas.setPointerCapture(event.pointerId);
    drag = { index: part.index, y, value: leaves[part.index] };
  });
  canvas.addEventListener("pointermove", (event) => {
    if (drag) change(drag.index, drag.value + Math.round((drag.y - pointer(view, event)[1]) / 7));
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (drag = null));

  fill(TREES[16].ends);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
