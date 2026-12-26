// A search as the computer does it: read the lists of the words, add up points, keep the best three.

import { View, colors, fade } from "../view.js";
import { caption, choice, h, player, readouts, stage } from "../ui.js";
import { WORD_COLORS, block, fixed, readable, tone, write } from "../language.js";
import { NOTES } from "../language-texts.js";

const [K1, B, KEEP] = [1.2, 0.75, 3];
const SEARCHES = [["river fish", "river fish"], ["bread soup", "bread soup"], ["the moon", "the moon"]];

export function mount(root, { TextIndex, wordsOf, wordRarity, wordWeight, bestScores }) {
  const index = new TextIndex();
  for (const [, text] of NOTES) index.add(text);
  const lengths = index.lengths();
  const all = lengths.reduce((a, b) => a + b, 0);

  const query = choice(root, "Search", SEARCHES, "river fish", () => build(true));
  const canvas = stage(root, "The points of each text as bars, and below them the lists of the words", "tall");
  const steps = player(root, { label: "Step", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { read: "List entries read", words: "Words in all texts", best: "Best three so far" });
  const view = new View(canvas, { flat: true });
  root.append(h("p", { class: "note" }, `The numbers under the bars are the ${NOTES.length} texts of the search above, in the order in which they were added.`));
  let lists = [];
  let work = [];
  let dirty = true;

  /** All steps in order: one for each entry of a list, then one for each text with points. */
  function build(again = false) {
    lists = wordsOf(query.value).map((word) => {
      const flat = index.list(word);
      const rarity = wordRarity("bm25", NOTES.length, flat.length / 2);
      const entries = Array.from({ length: flat.length / 2 }, (_, i) => {
        const [text, count] = [flat[2 * i], flat[2 * i + 1]];
        return { text, count, points: rarity * wordWeight("bm25", count, lengths[text], index.averageLength, K1, B) };
      });
      return { word, entries };
    });
    work = lists.flatMap(({ word, entries }, list) => entries.map((entry, i) => ({ list, i, word, ...entry })));
    const touched = [...new Set(work.map((w) => w.text))].sort((a, b) => a - b);
    work.push(...touched.map((text) => ({ check: true, text })));
    if (again) steps.restart();
    steps.setMax(work.length);
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const done = work.slice(0, steps.step);
    const now = done.at(-1);
    const read = done.filter((w) => !w.check);
    const checked = done.filter((w) => w.check).map((w) => w.text);

    // Points of each text, in a stack with one part for each word.
    const parts = NOTES.map(() => []);
    for (const w of read) parts[w.text].push([w.points, w.list]);
    const sums = parts.map((p) => p.reduce((s, [points]) => s + points, 0));
    const best = [...bestScores(Float64Array.from(sums, (s, t) => (checked.includes(t) ? s : 0)), KEEP)];
    const column = (width - 16) / NOTES.length;
    // One row of boxes for each list, which wraps if it is long. The bars get the rest of the height.
    const [w, r] = [Math.max(34, Math.min(46, width / 11)), 24];
    const perRow = Math.floor((width - 16) / (w + 4));
    const below = lists.reduce((sum, { entries }) => sum + 26 + Math.ceil(entries.length / perRow) * (r + 4), 26);
    const floor = height - below;
    const full = Math.max(...NOTES.map((_, t) => work.filter((w) => !w.check && w.text === t).reduce((s, w) => s + w.points, 0)));
    const tall = (floor - 40) / full;
    write(c, "Points of each text", 8, 18, { font: "600 12px system-ui, sans-serif", color: colors.muted });
    NOTES.forEach((_, t) => {
      const x = 8 + t * column;
      let y = floor;
      for (const [points, list] of parts[t]) {
        const size = points * tall;
        const faded = checked.length && !best.includes(t) ? 0.35 : 1;
        c.fillStyle = fade(tone(WORD_COLORS[list]), faded);
        c.fillRect(x + 1, y - size, column - 2, size - 1);
        y -= size;
      }
      if (now?.text === t) block(c, x, y - 2, column, floor - y + 3, { stroke: colors.ink, radius: 2, line: 2 });
      const place = best.indexOf(t);
      if (place >= 0) write(c, String(place + 1), x + column / 2, y - 8, { align: "center", font: "700 15px system-ui, sans-serif" });
      write(c, String(t + 1), x + column / 2, floor + 14, { align: "center", edge: false, color: now?.text === t ? colors.ink : colors.muted, font: `${now?.text === t ? 700 : 400} ${Math.min(11, column * 0.62)}px system-ui, sans-serif` });
    });

    let y = floor + 40;
    lists.forEach(({ word, entries }, list) => {
      write(c, `“${word}” is in ${entries.length} texts`, 8, y, { font: "600 12px system-ui, sans-serif", color: colors.muted });
      y += 8;
      entries.forEach((entry, i) => {
        const [x, top] = [8 + (i % perRow) * (w + 4), y + Math.floor(i / perRow) * (r + 4)];
        const active = now && !now.check && now.list === list && now.i === i;
        const seen = read.some((q) => q.list === list && q.i === i);
        const fill = seen ? tone(WORD_COLORS[list]) : colors.mid;
        block(c, x, top, w, r, { fill, stroke: active ? colors.ink : undefined, line: 2.5 });
        write(c, `${entry.text + 1}${entry.count > 1 ? ` ×${entry.count}` : ""}`, x + w / 2, top + 16, { align: "center", edge: false, color: readable(fill), font: "600 12px system-ui, sans-serif" });
      });
      y += Math.ceil(entries.length / perRow) * (r + 4) + 18;
    });

    numbers.set({
      read: `${read.length} of ${work.filter((q) => !q.check).length}`,
      words: all,
      best: best.length ? best.map((t) => t + 1).join(", ") : "none yet",
    });
    if (!now) say("The index already knows which texts have each word. The search only opens the lists of its words.");
    else if (!now.check) say(`Text ${now.text + 1} (${NOTES[now.text][0]}) has “${now.word}” ${now.count > 1 ? `${now.count} times` : "once"}. It gets ${fixed(now.points)} points.`);
    else if (best.includes(now.text)) say(`Text ${now.text + 1} has ${fixed(sums[now.text])} points. It is one of the best three so far, so it goes into the heap.`);
    else say(`Text ${now.text + 1} has only ${fixed(sums[now.text])} points, less than the third best. One comparison is enough to skip it.`);
  }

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
