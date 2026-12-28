// Counts rows of words or letters, and what usually comes after a row.

import { View, colors, fade } from "../view.js";
import { choice, controls, h, readouts, stage } from "../ui.js";
import { block, escape, fixed, formula, fraction, live, onDrag, textField, write } from "../language.js";
import { NOTES } from "../language-texts.js";

const TEXT = NOTES.filter(([name]) => /river|fish|Salmon|soup|mill|Boat/i.test(name)).map(([, text]) => text).join(" ");
const SHOWN = 12;

export function mount(root, { countNgrams }) {
  const kind = choice(root, "Count", [["words", "Rows of words"], ["letters", "Rows of letters"]], "words", () => count());
  const field = textField(root, "Text", TEXT, () => count(), { lines: 4, max: 4000 });
  const bar = controls(root);
  const n = bar.slider("Length of a row", { min: 1, max: 5, value: 2 }, () => count());
  const canvas = stage(root, "The most frequent rows as bars");
  canvas.classList.add("grab");
  const numbers = readouts(root, { all: "Rows in the text", different: "Different rows", once: "Rows that are there only once" });
  const box = h("div");
  root.append(box);
  const show = formula(box, `probability of the last one = ${fraction("count of the whole row", "count of all rows with the same start")}`);

  const view = new View(canvas, { flat: true });
  let rows = [];
  let starts = new Map();
  let chosen = 0;
  let dirty = true;

  const sign = (row) => (kind.value === "letters" ? row.replaceAll(" ", "␣").replaceAll("\n", "↵") : row);
  /** Everything but the last word or letter of a row. */
  const startOf = (row) => (kind.value === "letters" ? [...row].slice(0, -1).join("") : row.split(" ").slice(0, -1).join(" "));

  function count() {
    const found = countNgrams(field.value, n.value, kind.value === "words");
    const counts = found.counts;
    rows = found.rows.map((row, i) => ({ row, count: counts[i] }));
    found.free();
    starts = new Map();
    for (const { row, count } of rows) starts.set(startOf(row), (starts.get(startOf(row)) ?? 0) + count);
    chosen = 0;
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const shown = rows.slice(0, SHOWN);
    const line = (height - 16) / SHOWN;
    const font = `500 ${Math.min(14, line * 0.58)}px system-ui, sans-serif`;
    c.font = font;
    const names = Math.min(width * 0.45, Math.max(40, ...shown.map(({ row }) => c.measureText(sign(row)).width)) + 24);
    const most = shown[0]?.count ?? 1;
    shown.forEach(({ row, count }, i) => {
      const y = 8 + i * line;
      if (i === chosen) block(c, 4, y, width - 8, line, { fill: fade(colors.s2, 0.14) });
      write(c, sign(row), names - 8, y + line * 0.68, { align: "right", edge: false, font });
      const long = (count / most) * (width - names - 50);
      block(c, names, y + line * 0.18, Math.max(2, long), line * 0.64, { fill: i === chosen ? colors.s2 : colors.s1 });
      write(c, String(count), names + long + 8, y + line * 0.68, { edge: false, font });
    });
    const all = rows.reduce((sum, { count }) => sum + count, 0);
    numbers.set({ all, different: rows.length, once: rows.filter(({ count }) => count === 1).length });
    const pick = rows[chosen];
    if (!pick) {
      show("The text is too short for such a row.");
      return;
    }
    const start = startOf(pick.row);
    const total = starts.get(start);
    // The formula is HTML, and the reader can type anything.
    const safe = (row) => escape(sign(row));
    const last = safe(pick.row.slice(start.length).replace(/^ (?=.)/, ""));
    const p = live(fixed(pick.count / total), "s2");
    show(start
      ? `probability of “${live(last, "s2")}” after “${safe(start)}” = ${fraction(pick.count, total)} = ${p}`
      : `probability of “${live(last, "s2")}” anywhere = ${fraction(pick.count, total)} = ${p}`);
  }

  onDrag(canvas, (_, y) => {
    chosen = Math.max(0, Math.min(Math.min(SHOWN, rows.length) - 1, Math.floor((y - 8) / ((view.height - 16) / SHOWN))));
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    chosen = Math.max(0, Math.min(Math.min(SHOWN, rows.length) - 1, chosen + step));
    dirty = true;
  });

  count();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
