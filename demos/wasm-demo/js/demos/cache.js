// A small cache, and loops that read numbers from memory: each read is a hit or a miss.

import { colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, player, readouts } from "../ui.js";
import { box, groups, letters, sheet, setHeight } from "../flat.js";

const LINE = 8; // numbers
const LOOPS = {
  rows: ["Rows", 16, "Reads a matrix row by row. After a miss, the next seven numbers are in the same line."],
  columns: ["Columns", 16, "Reads the same matrix column by column. Each number is in another line, and when the loop comes back, the line is gone."],
  byColumns: ["Product", 8, "Computes the product of two matrices in the usual way: row times column. The three matrices are below each other in memory."],
  byRows: ["Product, better order", 8, "The same product, but the inner loop now goes along the rows. The number of multiplications is the same."],
  inBlocks: ["Product in blocks", 8, "The same product in blocks of 4 × 4 numbers, so that the loop uses a line more often before it leaves the cache."],
  structs: ["Objects", 32, "Each object has 8 numbers, but the loop needs only the first one. It loads all the others for nothing."],
  arrays: ["One list per field", 32, "Now the first numbers of all objects are next to each other. The loop uses everything that it loads."],
  list: ["Linked list", 64, "Each item says where the next one is. The items are anywhere in memory, so the loop jumps around."],
};

export function mount(root, { cacheTrace }) {
  const loop = choice(root, "Loop", Object.entries(LOOPS).map(([id, [name]]) => [id, name]), "rows", () => build(true));
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div", {}, h("h3", {}, "Memory")), h("div", {}, h("h3", {}, "Cache"))];
  pair.append(left, right);
  const memory = sheet(left, "The numbers in memory, 16 in a row", "low");
  const store = sheet(right, "The lines that are in the cache now", "low");
  right.append(h("h3", {}, "All reads so far"));
  const strip = sheet(right, "Every read as a thin bar: orange for a miss, green for a hit", "strip");
  legend(root, [["s2", "Miss: the line has to be loaded"], ["s3", "Hit: the line is in the cache"], ["muted", "Frame: line in the cache"]]);
  const steps = player(root, { label: "Read", interval: 0.03, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { reads: "Reads", misses: "Misses so far", rate: "Miss rate" });
  const ways = controls(root).select("Cache", [["1", "8 sets with 1 line"], ["2", "4 sets with 2 lines"], ["8", "1 set with 8 lines"]], "2", () => build(false));
  let trace = [];
  let size = 0;
  let state = { at: Infinity };
  let dirty = true;

  function build(play) {
    const [, n, text] = LOOPS[loop.value];
    trace = groups(cacheTrace(loop.value, n, 8 / Number(ways.value), Number(ways.value)), 3);
    size = LINE * Math.ceil((Math.max(...trace.map(([number]) => number)) + 1) / LINE);
    state.at = Infinity;
    say(text);
    if (play) steps.restart();
    steps.setMax(trace.length, trace.length);
    dirty = true;
  }

  function replay(step) {
    if (step < state.at) state = { at: 0, misses: 0, lines: new Array(8).fill(-1), last: new Array(size).fill(-1) };
    for (; state.at < step; state.at++) {
      const [number, hit, place] = trace[state.at];
      state.last[number] = hit;
      state.misses += 1 - hit;
      state.lines[place] = Math.floor(number / LINE);
    }
  }

  const tint = (hit) => (hit ? colors.s3 : colors.s2);

  function drawMemory(now) {
    const c = memory.context;
    const side = Math.min((memory.width - 12) / 16, 21);
    const rows = Math.ceil(size / 16);
    setHeight(memory, rows * side + 12);
    const left = (memory.width - 16 * side) / 2;
    memory.clear();
    for (let i = 0; i < size; i++) {
      const [x, y] = [left + (i % 16) * side, 6 + Math.floor(i / 16) * side];
      const hit = state.last[i];
      box(c, x + 1, y + 1, side - 2, side - 2, { fill: hit < 0 ? mix(colors.stage, colors.shape, 0.3) : fade(tint(hit), now?.[0] === i ? 1 : 0.5), radius: 2 });
    }
    for (const line of state.lines.filter((l) => l >= 0)) {
      box(c, left + (line % 2) * LINE * side, 6 + Math.floor(line / 2) * side, LINE * side, side, { stroke: colors.ink, line: 1.5, radius: 3 });
    }
    if (!now) return;
    const [x, y] = [left + (now[0] % 16) * side, 6 + Math.floor(now[0] / 16) * side];
    box(c, x - 1, y - 1, side + 2, side + 2, { stroke: tint(now[1]), line: 3 });
  }

  function drawCache(now) {
    const c = store.context;
    const perSet = Number(ways.value);
    const wide = (store.width - 60) / 2;
    const high = (store.height - 12) / 4;
    store.clear();
    state.lines.forEach((line, place) => {
      const [x, y] = [52 + (place % 2) * (wide + 4), 6 + Math.floor(place / 2) * high];
      const here = now?.[2] === place;
      const set = Math.floor(place / perSet);
      if (place % 2 === 0) letters(c, perSet === 1 ? `${set}, ${set + 1}` : `Set ${set}`, 26, y + high / 2 - 3, { size: 11, weight: 400, color: colors.muted });
      box(c, x, y, wide, high - 7, { fill: mix(colors.stage, colors.shape, line < 0 ? 0.1 : 0.35), stroke: here ? tint(now[1]) : colors.line, line: here ? 3 : 1 });
      if (line < 0) return letters(c, "empty", x + wide / 2, y + high / 2 - 4, { size: 11, weight: 400, color: colors.muted });
      const cell = (wide - 8) / LINE;
      for (let i = 0; i < LINE; i++) {
        const number = line * LINE + i;
        const used = here && now[0] === number;
        box(c, x + 4 + i * cell, y + 5, cell - 1, high - 17, { fill: used ? tint(now[1]) : fade(colors.muted, 0.18), radius: 2 });
        if (cell > 17) letters(c, String(number), x + 4 + (i + 0.5) * cell, y + high / 2 - 4, { size: 10, weight: used ? 700 : 400, color: used ? "#fff" : colors.ink });
      }
      if (cell <= 17) letters(c, `${line * LINE} … ${line * LINE + 7}`, x + wide / 2, y + high / 2 - 4, { size: 12 });
    });
  }

  function drawStrip(step) {
    const c = strip.context;
    const wide = strip.width / trace.length;
    strip.clear();
    trace.slice(0, step).forEach(([, hit], i) => {
      c.fillStyle = tint(hit);
      c.fillRect(i * wide, hit ? strip.height / 2 : 0, Math.max(wide, 0.7), strip.height);
    });
  }

  build(true);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && ![memory, store, strip].some((view) => view.dirty)) return;
      const step = steps.step;
      replay(step);
      const now = trace[step - 1];
      numbers.set({ reads: `${step} of ${trace.length}`, misses: state.misses, rate: step ? `${Math.round((100 * state.misses) / step)} %` : "–" });
      drawMemory(now);
      drawCache(now);
      drawStrip(step);
      dirty = memory.dirty = store.dirty = strip.dirty = false;
    },
  };
}
