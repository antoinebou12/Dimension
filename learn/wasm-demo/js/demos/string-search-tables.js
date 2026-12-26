// What two algorithms learn from the word before they search, and how much that saves.

import { colors, fade, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { choice, controls, digits, h, readouts } from "../ui.js";
import { Queue, box, bytesOf, field, letters, setHeight, sheet, sign } from "../flat.js";

const METHODS = [["naive", "Every place", "bad"], ["kmp", "Knuth-Morris-Pratt", "s2"], ["horspool", "Horspool", "s1"]];
const LENGTHS = [1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 28, 32];

export function mount(root, { searchBorders, searchSkips, searchCost }) {
  const input = field(controls(root), "Word", { value: "GATTACAGATA", size: 16, max: 20, onInput: () => learn() });
  const view = sheet(root, "The word with the table of Knuth, Morris and Pratt, and the table of Horspool", "low");
  root.append(h("h3", {}, "Comparisons for random texts"));
  const alphabet = choice(root, "Different letters in the text", [["2", "2 letters"], ["4", "4 letters, like DNA"], ["26", "26 letters"]], "4", () => measure());
  const chart = lineChart(root, { title: "Comparisons for each letter of the text", x: "Length of the word", y: "comparisons", height: 240 });
  const numbers = readouts(root, { short: "Horspool, word with 4 letters", long: "Horspool, word with 32 letters", naive: "Every place, 32 letters" });
  const queue = new Queue(5);
  let word = new Uint8Array();
  let borders = [];
  let skips = [];
  let dirty = true;

  function learn() {
    word = bytesOf(input.value);
    borders = [...searchBorders(word)];
    const all = searchSkips(word);
    skips = [...new Set(word)].map((byte) => [sign(byte), all[byte]]);
    skips.push(["others", word.length]);
    dirty = true;
  }

  function measure() {
    const lines = METHODS.map(([, name, color]) => ({ name, color, points: [] }));
    numbers.set({ short: "–", long: "–", naive: "–" });
    const jobs = LENGTHS.flatMap((length) => METHODS.map(([id], i) => ({ length, id, i })));
    queue.start(jobs.length, (job) => {
      const { length, id, i } = jobs[job];
      const cost = searchCost(id, Number(alphabet.value), length);
      lines[i].points.push([length, cost]);
      if (id === "horspool" && length === 4) numbers.set({ short: digits(cost, 2) });
      if (id === "horspool" && length === 32) numbers.set({ long: digits(cost, 2) });
      if (id === "naive" && length === 32) numbers.set({ naive: digits(cost, 3) });
      chart.update({ series: lines });
    });
  }

  function draw() {
    const c = view.context;
    const side = Math.min(30, (view.width - 12) / Math.max(1, word.length));
    const size = Math.min(14, 0.6 * side);
    const wide = 62;
    const columns = Math.max(1, Math.floor((view.width - 12) / wide));
    const second = 118;
    setHeight(view, second + 26 + Math.ceil(skips.length / columns) * 34);
    view.clear();
    letters(c, "Knuth-Morris-Pratt: letters that fit again", 8, 16, { align: "left", size: 12 });
    word.forEach((byte, i) => {
      const x = 6 + i * side;
      box(c, x + 1, 32, side - 2, 28, { fill: borders[i] ? fade(colors.s3, 0.4) : mix(colors.stage, colors.shape, 0.3) });
      letters(c, sign(byte), x + side / 2, 46, { size, mono: true });
      letters(c, String(borders[i]), x + side / 2, 74, { size, weight: borders[i] ? 700 : 400, color: borders[i] ? colors.ink : colors.muted });
    });
    letters(c, "Horspool: how far the word moves", 8, second, { align: "left", size: 12 });
    skips.forEach(([name, skip], i) => {
      const [x, y] = [6 + (i % columns) * wide, second + 18 + Math.floor(i / columns) * 34];
      box(c, x + 1, y, wide - 6, 26, { fill: fade(colors.s1, 0.1 + (0.35 * skip) / Math.max(1, word.length)) });
      letters(c, name, x + 7, y + 13, { align: "left", size: name.length > 1 ? 10 : 13, mono: name.length === 1 });
      letters(c, String(skip), x + wide - 11, y + 13, { align: "right", size: 13 });
    });
  }

  learn();
  measure();
  return {
    redraw: () => (dirty = true),
    frame() {
      queue.run();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
