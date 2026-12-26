// The table of the edit distance fills up, and then the way back shows the edits.

import { View, colors, mix } from "../view.js";
import { caption, h, player, readouts, stage } from "../ui.js";
import { block, examples, formula, live, onDrag, readable, textField, write } from "../language.js";
import { NOTES } from "../language-texts.js";

const MOST = 12;
const EDITS = [["muted", "keep"], ["s2", "replace"], ["s3", "insert"], ["bad", "delete"]];
const TRY = [["water, winter", "water winter"], ["kitten, sitting", "kitten sitting"], ["brigde, bridge", "brigde bridge"], ["flour, flower", "flour flower"]];

export function mount(root, { editTable, editPath, spellingSuggestions, wordsOf }) {
  const known = [...new Set(NOTES.flatMap(([, text]) => wordsOf(text)))].sort();
  const row = h("div", { class: "pair" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const from = textField(left, "From", "water", () => build(true), { max: MOST });
  const to = textField(right, "To", "winter", () => build(true), { max: MOST });
  examples(root, TRY, (pair) => {
    [from.value, to.value] = pair.split(" ");
    build(true);
  });
  const canvas = stage(root, "The table of distances between the starts of both words, with the best way through it");
  canvas.classList.add("grab");
  const steps = player(root, { label: "Step", interval: 0.12, onChange: (step) => {
    if (step > 0) picked = null;
    dirty = true;
  } });
  const say = caption(root);
  const list = h("ol", { class: "edits", "data-value": "edits" });
  root.append(list);
  const numbers = readouts(root, { distance: "Edits needed", cells: "Cells filled" });
  const box = h("div");
  root.append(box);
  const show = formula(box, "cell = min(above + 1, left + 1, corner + (0 if both letters are the same, else 1))", [
    ["above", "delete a letter of the first word"],
    ["left", "insert a letter of the second word"],
    ["corner", "keep the letter, or replace it"],
  ]);
  root.append(h("h3", {}, "Did you mean?"), h("p", { class: "note" }, `Words with at most two edits to the first word, from a list of the ${known.length} words in the texts of the search page. Click one to compare.`));
  const near = h("div", { class: "examples", "data-value": "near" });
  root.append(near);

  const view = new View(canvas, { flat: true });
  let a = [];
  let b = [];
  let table = [];
  let path = [];
  let picked = null;
  let place = null;
  let dirty = true;

  function build(again = false) {
    a = [...from.value];
    b = [...to.value];
    table = editTable(from.value, to.value);
    // The cells on the best way, from the first corner to the last one.
    let [i, j] = [0, 0];
    path = [...editPath(from.value, to.value)].map((edit) => {
      if (edit !== 2) i += 1;
      if (edit !== 3) j += 1;
      return { edit, i, j };
    });
    picked = null;
    if (again) steps.restart();
    steps.setMax(a.length * b.length + path.length);
    suggest();
    dirty = true;
  }

  function suggest() {
    const words = spellingSuggestions(from.value.toLowerCase(), known, 2, 8);
    near.replaceChildren(...words.map((word) => h("button", { type: "button", onclick: () => {
      to.value = word;
      build(true);
    } }, word)));
    if (!words.length) near.append("No word in the list is this close.");
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const [rows, columns] = [a.length + 1, b.length + 1];
    const cell = Math.min((width - 24) / (columns + 1), (height - 20) / (rows + 1), 46);
    const x0 = Math.max(12, (width - cell * (columns + 1)) / 2) + cell;
    const y0 = (height - cell * (rows + 1)) / 2 + cell;
    place = { x0, y0, cell };
    const filled = Math.min(steps.step, a.length * b.length);
    const back = steps.step - a.length * b.length;
    const font = `600 ${cell * 0.42}px system-ui, sans-serif`;
    a.forEach((letter, i) => write(c, letter, x0 - cell * 0.5, y0 + (i + 1.64) * cell, { align: "center", edge: false, font }));
    b.forEach((letter, j) => write(c, letter, x0 + (j + 1.5) * cell, y0 - cell * 0.36, { align: "center", edge: false, font }));
    const largest = Math.max(1, ...table);
    // The way back starts at the last cell, so it grows from the end.
    const way = back > 0 ? path.slice(path.length - back) : [];
    const last = filled - 1;
    const now = picked ?? (back > 0 ? path[path.length - back] : filled ? { i: Math.floor(last / b.length) + 1, j: (last % b.length) + 1 } : null);
    for (let i = 0; i < rows; i++) {
      for (let j = 0; j < columns; j++) {
        const known = !i || !j || (i - 1) * b.length + j <= filled;
        const value = table[i * columns + j];
        const on = way.find((p) => p.i === i && p.j === j) ?? (back >= path.length && !i && !j && path.length ? { edit: 0 } : null);
        const fill = known ? mix(colors.stage, colors.s1, 0.08 + 0.55 * (value / largest)) : colors.stage;
        const [x, y] = [x0 + j * cell, y0 + i * cell];
        block(c, x, y, cell - 2, cell - 2, { fill, stroke: known ? undefined : colors.line, line: 1 });
        if (on) block(c, x + 1, y + 1, cell - 4, cell - 4, { stroke: colors[EDITS[on.edit][0]], line: 3 });
        if (known) write(c, String(value), x + cell / 2 - 1, y + cell * 0.62, { align: "center", edge: false, color: readable(fill), font: `${on ? 700 : 400} ${cell * 0.4}px system-ui, sans-serif` });
        if (now && now.i === i && now.j === j) block(c, x - 1, y - 1, cell, cell, { stroke: colors.ink, line: 2 });
      }
    }

    numbers.set({ distance: table.at(-1), cells: `${filled} of ${a.length * b.length}` });
    list.replaceChildren(...(back >= path.length || !a.length || !b.length ? path : []).map(({ edit, i, j }) =>
      h("li", { style: `--edit: var(--${EDITS[edit][0]})` },
        [`keep ${a[i - 1]}`, `replace ${a[i - 1]} by ${b[j - 1]}`, `insert ${b[j - 1]}`, `delete ${a[i - 1]}`][edit])));
    explain(now, back);
  }

  function explain(now, back) {
    if (!now || !now.i || !now.j) {
      say("The first row and column are easy: from an empty word, every letter is one insertion. To an empty word, every letter is one deletion.");
      show("Each other cell needs only three neighbors.");
      return;
    }
    const { i, j } = now;
    const at = (y, x) => table[y * (b.length + 1) + x];
    const same = a[i - 1] === b[j - 1];
    const [start, end] = [a.slice(0, i).join(""), b.slice(0, j).join("")];
    show(`cell = min(${at(i - 1, j)} + 1, ${at(i, j - 1)} + 1, ${at(i - 1, j - 1)} + ${same ? 0 : 1}) = ${live(at(i, j), "s1")}`);
    if (back > 0 && !picked) say(back >= path.length ? "The way is complete. Read the edits from the first to the last letter." : "Now go back from the last cell, always to the neighbor that gave the smallest number.");
    else say(`From “${start}” to “${end}” takes ${at(i, j)} ${at(i, j) === 1 ? "edit" : "edits"}. The letters “${a[i - 1]}” and “${b[j - 1]}” are ${same ? "the same, so the corner costs nothing" : "different, so the corner costs 1"}.`);
  }

  function pick(i, j) {
    if (!a.length || !b.length) return;
    steps.go(a.length * b.length + path.length);
    picked = { i: Math.max(1, Math.min(a.length, i)), j: Math.max(1, Math.min(b.length, j)) };
    dirty = true;
  }

  onDrag(canvas, (x, y) => {
    if (!place) return false;
    pick(Math.floor((y - place.y0) / place.cell), Math.floor((x - place.x0) / place.cell));
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const move = { ArrowLeft: [0, -1], ArrowRight: [0, 1], ArrowUp: [-1, 0], ArrowDown: [1, 0] }[e.key];
    if (!move) return;
    e.preventDefault();
    const { i, j } = picked ?? { i: a.length, j: b.length };
    pick(i + move[0], j + move[1]);
  });

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
