// A small grid in which every place shows the tiles that are still possible.

import { View, colors, fade } from "../view.js";
import { label } from "../plot.js";
import { SETS, TileSheet } from "../tiles.js";
import { caption, choice, controls, h, player, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS] = [8, 6];
const KINDS = ["roads", "rivers", "village", "coast"].map((id) => [id, SETS[id].name]);
const [START, CHOSE, TOOK_BACK, AGAIN, READER] = [0, 1, 2, 3, 4];

const bits = (set) => {
  const out = [];
  for (let rest = set >>> 0, i = 0; rest; rest >>>= 1, i++) if (rest & 1) out.push(i);
  return out;
};
const size = (set) => bits(set).length;
const many = (n, one, more = `${one}s`) => `${n} ${n === 1 ? one : more}`;

export function mount(root, { TileStory, tileEdges }) {
  const kind = choice(root, "Tiles", KINDS, "roads", () => begin(true));
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const canvas = stage(left, "A grid of 8 by 6 places. Each place shows all tiles that are still possible there. Click a place, or go to it with the arrow keys", "tile-grid");
  canvas.tabIndex = 0;
  const say = caption(side);
  const heading = h("h3", {}, "");
  const palette = h("div", { class: "tile-palette", role: "group", "aria-label": "Tiles that are possible at the marked place" });
  side.append(heading, palette);
  const numbers = readouts(side, { left: "Possible tiles, all places", ends: "Dead ends" });
  const steps = player(root, { label: "Step", interval: 0.45, onChange: () => (dirty = true) });
  const bar = controls(root);
  const order = bar.select("Next place", [["least", "The one with the least choice"], ["any", "Any place"]], "least", () => begin(true));
  bar.button("New map", () => {
    seed += 1;
    begin(true);
  });
  bar.button("Show a dead end", () => findDeadEnd());

  const view = new View(canvas, { flat: true });
  let sheet = null;
  let story = null;
  let seed = 1;
  /** The place whose tiles are in the list. */
  let marked = 3 * COLUMNS + 3;
  let shown = "";
  let dirty = true;

  const make = (name, start) => new TileStory(name, COLUMNS, ROWS, start, order.value === "any");

  function begin(replay = false) {
    story?.free();
    sheet = new TileSheet(tileEdges, kind.value);
    story = make(kind.value, seed);
    if (replay) steps.restart();
    steps.setMax(story.steps);
    dirty = true;
  }

  /** Looks for a map where the search runs into a dead end, and goes to the step before it. */
  function findDeadEnd() {
    order.value = "any";
    if (kind.value === "roads" || kind.value === "coast") kind.value = "rivers";
    for (let i = 0; i < 300; i++) {
      seed += 1;
      const next = make(kind.value, seed);
      const first = Array.from({ length: next.steps + 1 }, (_, k) => k).find((k) => next.deadEnd(k) >= 0);
      next.free();
      if (first === undefined) continue;
      begin();
      steps.go(first);
      marked = story.deadEnd(first);
      return;
    }
  }

  /** Side of a place in pixels, and the corner of the grid. */
  function layout() {
    const cell = Math.min((view.width - 8) / COLUMNS, (view.height - 8) / ROWS);
    return { cell, x: (view.width - cell * COLUMNS) / 2, y: (view.height - cell * ROWS) / 2 };
  }

  canvas.addEventListener("pointerdown", (e) => {
    const { cell, x, y } = layout();
    const box = canvas.getBoundingClientRect();
    const [column, row] = [Math.floor((e.clientX - box.left - x) / cell), Math.floor((e.clientY - box.top - y) / cell)];
    if (column < 0 || row < 0 || column >= COLUMNS || row >= ROWS) return;
    marked = row * COLUMNS + column;
    dirty = true;
  });
  canvas.addEventListener("keydown", (e) => {
    const [column, row] = [marked % COLUMNS, Math.floor(marked / COLUMNS)];
    const to = { ArrowLeft: [column - 1, row], ArrowRight: [column + 1, row], ArrowUp: [column, row - 1], ArrowDown: [column, row + 1] }[e.key];
    if (!to) return;
    e.preventDefault();
    if (to[0] >= 0 && to[1] >= 0 && to[0] < COLUMNS && to[1] < ROWS) marked = to[1] * COLUMNS + to[0];
    dirty = true;
  });

  function choose(tile) {
    const step = steps.step;
    if (!story.choose(step, marked, tile)) return;
    // The new steps come after this one. Show the choice, and play from there.
    steps.setMax(story.steps, step + 1);
    if (steps.step < story.steps) steps.play();
    canvas.focus({ preventScroll: true });
  }

  /** The list of tiles for the marked place. It is only rebuilt if it changes, to keep the focus. */
  function fillPalette(set) {
    const key = `${kind.value} ${marked} ${set}`;
    if (key === shown) return;
    shown = key;
    const tiles = bits(set);
    const where = `Column ${(marked % COLUMNS) + 1}, row ${Math.floor(marked / COLUMNS) + 1}`;
    heading.textContent = `${where}: ${tiles.length === 1 ? "decided" : tiles.length ? `${tiles.length} tiles are possible` : "no tile is possible"}`;
    palette.replaceChildren(...tiles.map((tile) => {
      const picture = h("canvas", { width: 48, height: 48 });
      sheet.draw(picture.getContext("2d"), tile, 0, 0, 48);
      return h("button", { type: "button", disabled: tiles.length === 1, title: sheet.describe(tile), "aria-label": `Choose: ${sheet.describe(tile)}`, onclick: () => choose(tile) }, picture);
    }));
  }

  function draw() {
    const { step } = steps;
    const now = story.options(step);
    const [what, place, tile] = story.event(step);
    const before = step ? story.options(step - 1) : now;
    const dead = story.deadEnd(step);
    const { cell, x, y } = layout();
    const corner = (i) => [x + (i % COLUMNS) * cell, y + Math.floor(i / COLUMNS) * cell];
    const c = view.context;
    view.clear();
    now.forEach((set, i) => {
      const [px, py] = corner(i);
      const tiles = bits(set);
      if (tiles.length === 1) {
        sheet.draw(c, tiles[0], px, py, cell + 0.5);
        return;
      }
      c.fillStyle = tiles.length ? colors.stage : fade(colors.bad, 0.35);
      c.fillRect(px, py, cell, cell);
      // Each tile keeps its place in the small table, so that you can see which ones go away.
      const across = Math.ceil(Math.sqrt(sheet.pictures.length));
      const part = (cell - 4) / across;
      const top = (cell - part * Math.ceil(sheet.pictures.length / across)) / 2;
      for (const k of tiles) sheet.draw(c, k, px + 2 + (k % across) * part + 0.5, py + top + Math.floor(k / across) * part + 0.5, part - 1);
    });
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    for (let i = 0; i < now.length; i++) {
      if (size(now[i]) !== 1) c.strokeRect(...corner(i), cell, cell);
    }
    const frame = (i, color, width, inset = 0) => {
      const [px, py] = corner(i);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.strokeRect(px + inset, py + inset, cell - 2 * inset, cell - 2 * inset);
    };
    // What changed in this step.
    let changed = 0;
    let gone = 0;
    now.forEach((set, i) => {
      if (set === before[i] || i === place) return;
      changed += 1;
      gone += size(before[i]) - size(set);
      frame(i, fade(colors.s1, 0.9), 2, 1);
    });
    if (dead >= 0) {
      const [px, py] = corner(dead);
      frame(dead, colors.bad, 4, 2);
      label(c, px + cell / 2, py + cell / 2 + 5, "0", { align: "center", size: 16, color: colors.bad });
    }
    if (what === CHOSE || what === READER || what === TOOK_BACK) frame(place, colors.s2, 4, 2);
    c.setLineDash([4, 3]);
    frame(marked, colors.ink, 2, 4);
    c.setLineDash([]);
    fillPalette(now[marked]);

    let ends = 0;
    for (let k = 1; k <= step; k++) ends += story.event(k)[0] === TOOK_BACK;
    numbers.set({ left: now.reduce((sum, set) => sum + size(set), 0), ends });
    say(sentence({ what, step, tile, place, options: size(before[place]), changed, gone, dead, now }));
  }

  function sentence({ what, step, tile, place, options, changed, gone, dead, now }) {
    const effect = changed
      ? `Next to it, ${many(gone, "tile")} in ${many(changed, "place")} no longer ${gone === 1 ? "fits" : "fit"}.`
      : "Nothing else changes.";
    const least = Math.min(...story.options(Math.max(0, step - 1)).map(size).filter((n) => n > 1));
    if (what === START) return "At the start, every place can become any tile.";
    if (dead >= 0) return "One place has no tile left (red). So the last choice was wrong, although it did not look like it.";
    if (what === TOOK_BACK) return "Back to the grid before that choice. This tile is now forbidden at the orange place, and the search goes on with the others.";
    if (what === AGAIN) return "Too many dead ends. The search starts again with other random numbers.";
    if (step === story.steps && now.every((set) => size(set) === 1)) return "All places are decided, and all edges fit.";
    if (what === READER) return `You chose “${sheet.describe(tile)}”. ${effect}`;
    const why = options === least && order.value === "least" ? `${many(options, "tile")} left, and no place had fewer` : `${many(options, "tile")} left`;
    return `The orange place had ${why}. Chance decided for “${sheet.describe(tile)}”. ${effect}`;
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
