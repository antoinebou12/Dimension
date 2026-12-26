// A search box over a few short texts, with the points of each word.

import { View, colors, fade } from "../view.js";
import { choice, controls, h, stage } from "../ui.js";
import { WORD_COLORS, examples, fixed, formula, fraction, live, textField, tone, write } from "../language.js";
import { NOTES, SEARCHES } from "../language-texts.js";

export function mount(root, { TextIndex, wordsOf, wordsAndGaps }) {
  const index = new TextIndex();
  for (const [, text] of NOTES) index.add(text);
  const lengths = index.lengths();
  const average = index.averageLength;
  const pieces = NOTES.map(([, text]) => wordsAndGaps(text));
  const blocks = NOTES.map(([, text]) => wordsOf(text));

  const field = textField(root, "Search", SEARCHES[0], () => search(true), { max: 60 });
  examples(root, SEARCHES, (text) => {
    field.value = text;
    search(true);
  });
  const scoring = choice(root, "Scoring", [["bm25", "BM25"], ["tf-idf", "Count × rarity (TF-IDF)"]], "bm25", () => search());
  const row = h("div", { class: "main-side" });
  root.append(row);
  const left = h("div");
  const list = h("ol", { class: "hits", "data-value": "hits" });
  left.append(h("h3", {}, "Best texts"), list);
  row.append(left);
  const right = h("div");
  row.append(right);
  right.append(h("h3", {}, "All texts, one small box for each word"));
  const view = new View(stage(right, "One line of boxes for each text. The words of the search are colored."), { flat: true });
  const bar = controls(root);
  const k1 = bar.slider("k1: more copies count", { min: 0, max: 3, step: 0.05, value: 1.2, format: (v) => v.toFixed(2) }, () => search());
  const b = bar.slider("b: long texts lose", { min: 0, max: 1, step: 0.01, value: 0.75, format: (v) => v.toFixed(2) }, () => search());
  const opened = h("div", { class: "opened" });
  root.append(opened);
  const sum = h("div");
  root.append(sum);
  const show = formula(sum,
    `score = sum over the words of the search: ln(1 + ${fraction("<var>N</var> − <var>n</var> + 0.5", "<var>n</var> + 0.5")}) × ${fraction("<var>f</var> · (<var>k</var><sub>1</sub> + 1)", "<var>f</var> + <var>k</var><sub>1</sub> · (1 − <var>b</var> + <var>b</var> · <var>L</var> / <var>A</var>)")}`,
    [
      ["<var>N</var>", "number of texts"],
      ["<var>n</var>", "number of texts with the word"],
      ["<var>f</var>", "how often the word is in this text"],
      ["<var>L</var>", "length of this text in words"],
      ["<var>A</var>", "length of an average text"],
      ["<var>k</var><sub>1</sub>, <var>b</var>", "the two settings"],
    ]);

  let hits = [];
  let chosen = 0;
  let words = [];
  // Where each text is in the picture. The lines slide to their new places.
  const places = NOTES.map((_, i) => i);
  let goals = [...places];
  let dirty = true;

  const colorOf = (i) => WORD_COLORS[i % WORD_COLORS.length];

  function search(fresh = false) {
    const settings = [scoring.value, k1.value, b.value];
    // A word that is twice in the search would count twice, which is confusing here.
    words = [...new Set(wordsOf(field.value))].slice(0, WORD_COLORS.length);
    const query = words.join(" ");
    const flat = index.search(query, NOTES.length, ...settings);
    hits = Array.from({ length: flat.length / 2 }, (_, i) => {
      const text = flat[2 * i];
      const numbers = index.explain(query, text, ...settings);
      const parts = words.map((word, w) => ({
        word, count: numbers[4 * w], texts: numbers[4 * w + 1], rarity: numbers[4 * w + 2], weight: numbers[4 * w + 3],
      }));
      return { text, score: flat[2 * i + 1], parts };
    });
    if (fresh || !hits.some((hit) => hit.text === chosen)) chosen = hits[0]?.text ?? -1;
    const order = [...hits.map((hit) => hit.text), ...NOTES.keys()].filter((t, i, all) => all.indexOf(t) === i);
    goals = NOTES.map((_, text) => order.indexOf(text));
    drawList();
    explain();
    dirty = true;
  }

  function drawList() {
    const best = Math.max(...hits.map((hit) => hit.score), 1e-9);
    list.replaceChildren(...hits.slice(0, 6).map(({ text, score, parts }) => {
      const bars = parts.map(({ word, rarity, weight }, w) =>
        h("i", { title: `${word}: ${fixed(rarity * weight)}`, style: `width: ${(100 * rarity * weight) / best}%; background: var(--${colorOf(w)})` }));
      return h("li", {}, h("button", {
        type: "button", "aria-current": text === chosen ? "true" : null,
        onclick: () => {
          chosen = text;
          drawList();
          explain();
          dirty = true;
        },
      }, h("span", { class: "hit-name" }, NOTES[text][0]), h("span", { class: "hit-score" }, fixed(score)), h("span", { class: "hit-bar" }, ...bars)));
    }));
    if (!hits.length) list.append(h("li", { class: "hits-empty" }, "No text has any of these words. The search only knows exact words: “cat” does not find “cats”."));
    list.append(h("li", { class: "hits-more" }, hits.length > 6 ? `and ${hits.length - 6} more with fewer points` : ""));
  }

  function explain() {
    const hit = hits.find(({ text }) => text === chosen);
    if (!hit) {
      opened.replaceChildren();
      show("Search for a word to see its numbers.");
      return;
    }
    const [title] = NOTES[hit.text];
    opened.replaceChildren(h("b", {}, `${title}: `), ...pieces[hit.text].map((piece, i) => {
      const w = i % 2 ? words.indexOf(piece.toLowerCase()) : -1;
      return w < 0 ? piece : h("mark", { style: `background: var(--${colorOf(w)})` }, piece);
    }));
    const [k, c] = [k1.value.toFixed(2), b.value.toFixed(2)];
    const lines = hit.parts.map((part, w) => {
      const name = live(part.word, colorOf(w));
      if (!part.count) return `${name}: is not in this text, 0 points`;
      const points = `= ${fixed(part.rarity)} × ${fixed(part.weight)} = ${live(fixed(part.rarity * part.weight), colorOf(w))}`;
      if (scoring.value === "tf-idf") return `${name}: ln(${fraction(NOTES.length, part.texts)}) × ${part.count} ${points}`;
      return `${name}: ln(1 + ${fraction(`${NOTES.length} − ${part.texts} + 0.5`, `${part.texts} + 0.5`)}) × ${fraction(`${part.count} · (${k} + 1)`, `${part.count} + ${k} · (1 − ${c} + ${c} · ${lengths[hit.text]} / ${average.toFixed(1)})`)} ${points}`;
    });
    show([...lines, `score = ${live(fixed(hit.score))}`].map((line) => `<div>${line}</div>`).join(""));
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    c.font = `600 ${Math.min(11.5, ((height - 8) / NOTES.length) * 0.85)}px system-ui, sans-serif`;
    const title = 16 + Math.max(...NOTES.map(([name]) => c.measureText(name).width));
    const line = (height - 8) / NOTES.length;
    const longest = Math.max(...lengths);
    const unit = (width - title - 8) / longest;
    blocks.forEach((text, t) => {
      const y = 4 + places[t] * line;
      const found = hits.some((hit) => hit.text === t);
      if (t === chosen) {
        c.fillStyle = fade(colors.s1, 0.12);
        c.fillRect(0, y, width, line);
      }
      write(c, NOTES[t][0], 6, y + line / 2 + 4, { color: found ? colors.ink : colors.muted, font: `${found ? 600 : 400} ${Math.min(11.5, line * 0.85)}px system-ui, sans-serif`, edge: false });
      text.forEach((word, i) => {
        const w = words.indexOf(word);
        c.fillStyle = w < 0 ? fade(colors.shape, found ? 0.6 : 0.3) : tone(colorOf(w));
        c.fillRect(title + i * unit, y + line * 0.18, Math.max(1, unit - 1), line * 0.64);
      });
    });
  }

  search(true);
  places.splice(0, places.length, ...goals);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      places.forEach((place, t) => {
        if (place === goals[t]) return;
        const next = place + (goals[t] - place) * Math.min(1, 10 * dt);
        places[t] = Math.abs(next - goals[t]) < 0.01 ? goals[t] : next;
        dirty = true;
      });
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
