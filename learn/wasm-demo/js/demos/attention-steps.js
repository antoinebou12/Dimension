// One attention head on a sentence of five words, with small matrices that you can change.

import { View, colors, diverging, mix } from "../view.js";
import { caption, choice, controls, h, player, stage } from "../ui.js";
import { block, fixed, formula, live, numberTable, onDrag, readable, write } from "../language.js";

const WORDS = ["red", "fish", "eats", "green", "plants"];
const FACTS = ["thing", "color", "action", "hue"];
const [WIDTH, SIZE, COUNT] = [4, 2, WORDS.length];
// What each word is: a thing, a color, an action, and +1 for red or −1 for green.
const VECTORS = [
  0, 1, 0, 1,
  1, 0, 0, 0,
  0, 0, 1, 0,
  0, 1, 0, -1,
  1, 0, 0, 0,
];
// The keys are turned by one radian against the queries. With positions, a word then likes the word
// directly before it best.
const HEADS = {
  color: { word: 4, matrices: [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1.1, 1.7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0] },
  actor: { word: 2, matrices: [0, 0, 0, 0, 2, 0, 0, 0, 1.1, 1.7, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0] },
};
const STEPS = ["scores", "scaled", "masked", "weights", "output"];

export function mount(root, { attentionSteps }) {
  const head = choice(root, "Head", [["color", "Head 1: things look for a color"], ["actor", "Head 2: actions look for a thing"]], "color", (name) => {
    matrices = Float32Array.from(HEADS[name].matrices);
    chosen = HEADS[name].word;
    fill();
    run();
  });
  const canvas = stage(root, "The queries, keys and values of five words, the table of scores, and the answers", "low");
  canvas.classList.add("grab", "attention-stage");
  const steps = player(root, { label: "Step", interval: 1.6, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const positions = bar.toggle("Turn by position", false, () => run());
  const causal = bar.toggle("Hide later words", true, () => run());
  const box = h("div");
  root.append(box);
  const show = formula(box,
    `attention = softmax(<var>Q</var> · <var>K</var><sup>T</sup> / √<var>d</var>) · <var>V</var>`, [
      ["<var>Q</var>, <var>K</var>, <var>V</var>", "tables of queries, keys and values, one row for each word"],
      ["<sup>T</sup>", "rows become columns, so that each query meets each key"],
      ["<var>d</var>", "how many numbers a key has, here 2"],
    ]);
  root.append(h("h3", {}, "The numbers behind it"), h("p", { class: "note" }, "Change any number. The hue is 1 for red and −1 for green. The three matrices turn each word into its query, key and value."));
  const grids = h("div", { class: "number-grids" });
  root.append(grids);

  const view = new View(canvas, { flat: true });
  const words = Float32Array.from(VECTORS);
  let matrices = Float32Array.from(HEADS.color.matrices);
  let chosen = HEADS.color.word;
  let result = null;
  let open = null;
  let dirty = true;
  let place = null;

  const inputs = [
    grid("Words", WORDS, FACTS, () => words, 0),
    ...["Query matrix", "Key matrix", "Value matrix"].map((name, m) => grid(name, FACTS, ["1", "2"], () => matrices, m * WIDTH * SIZE)),
  ].flat();

  /** A table of number fields that writes into a part of an array. */
  function grid(title, rows, columns, target, start) {
    const cells = [];
    const table = h("table", { class: "number-grid" }, h("caption", {}, title),
      h("tr", {}, h("td"), ...(columns.length > 2 ? columns : ["", ""]).map((name) => h("th", { class: "wide" }, name))),
      ...rows.map((name, i) => h("tr", {}, h("th", { scope: "row" }, name), ...columns.map((column, j) => {
        const at = start + i * columns.length + j;
        const input = h("input", { type: "number", step: 0.1, min: -9, max: 9, "aria-label": `${title}: ${name}, ${column}` });
        input.addEventListener("input", () => {
          target()[at] = Math.max(-9, Math.min(9, Number(input.value) || 0));
          paint(input, target()[at]);
          run();
        });
        cells.push({ input, at, target });
        return h("td", {}, input);
      }))));
    grids.append(h("div", { class: "scroll-x" }, table));
    return cells;
  }

  function paint(input, value) {
    const color = diverging(value / 2);
    input.style.background = color;
    input.style.color = readable(color);
  }

  function fill() {
    for (const { input, at, target } of inputs) {
      input.value = Math.round(target()[at] * 100) / 100;
      paint(input, target()[at]);
    }
  }

  function run() {
    const once = (hide) => {
      const s = attentionSteps(words, matrices, WIDTH, SIZE, hide, positions.checked);
      const tables = { queries: s.queries, keys: s.keys, values: s.values, scores: s.scores, scaled: s.scaled, weights: s.weights, output: s.output };
      s.free();
      return tables;
    };
    result = once(causal.checked);
    open = once(false);
    steps.setMax(STEPS.length);
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const now = steps.step;
    const wide = width > 640;
    const names = wide ? 58 : 46;
    // Wide: everything in one row. Narrow: queries, keys and values above, the rest below.
    const cell = wide
      ? [Math.min(52, (width - names - 90) / 13), Math.min(36, (height - 70) / COUNT)]
      : [(width - names - 30) / 7, (height - 108) / (2 * COUNT)];
    const [w, r] = cell;
    const top = wide ? (height - COUNT * r) / 2 + 8 : 34;
    const lower = wide ? top : top + COUNT * r + 58;
    const gap = wide ? 22 : 10;
    const color = (limit) => (value) => diverging(value / limit);

    const label = (x, y) => WORDS.forEach((word, i) =>
      write(c, word, x - 8, y + (i + 0.5) * r + 4, { align: "right", edge: false, color: i === chosen ? colors.ink : colors.muted, font: `${i === chosen ? 700 : 400} 12px system-ui, sans-serif` }));
    label(names, top);
    const row = (y, x0, x1) => block(c, x0 - 2, y + chosen * r - 2, x1 - x0 + 2, r + 2, { stroke: colors.s2, line: 2 });

    let x = names;
    const small = (title, table) => {
      numberTable(c, { x, y: top, cell, rows: COUNT, columns: SIZE, title, color: color(2.2), value: (i, j) => table[i * SIZE + j] });
      x += SIZE * w + gap;
    };
    const qx = x;
    small("Query", result.queries);
    row(top, qx, qx + SIZE * w);
    const kx = x;
    small("Key", result.keys);
    if (now === 1) block(c, kx - 2, top - 2, SIZE * w + 2, COUNT * r + 2, { stroke: colors.s1, line: 2 });
    const vx = x;
    small("Value", result.values);
    if (now === 5) block(c, vx - 2, top - 2, SIZE * w + 2, COUNT * r + 2, { stroke: colors.s1, line: 2 });

    if (wide) x += 14;
    else {
      x = names;
      label(names, lower);
    }
    const kind = STEPS[Math.max(0, now - 1)];
    const table = { scores: open.scores, scaled: open.scaled, masked: result.scaled, weights: result.weights, output: result.weights }[kind];
    const shares = kind === "weights" || kind === "output";
    numberTable(c, {
      x, y: lower, cell, rows: COUNT, columns: COUNT, decimals: shares ? 2 : 1,
      color: shares ? (value) => mix(colors.stage, colors.s1, 0.06 + 0.94 * value) : color(kind === "scores" ? 4 : 3),
      value: (i, j) => (now ? table[i * COUNT + j] : undefined),
    });
    // The title of each column is the word that is looked at.
    WORDS.forEach((word, j) => write(c, wide || w > 34 ? word : word.slice(0, 3), x + (j + 0.5) * w - 1, lower - 8, { align: "center", edge: false, color: colors.muted, font: "12px system-ui, sans-serif" }));
    write(c, { scores: "Scores", scaled: "Scores / √2", masked: "Later words closed", weights: "Weights", output: "Weights" }[kind], x, lower - 26, { edge: false, color: colors.muted, font: "600 12px system-ui, sans-serif" });
    if (now) row(lower, x, x + COUNT * w);
    place = { x, y: lower, w: COUNT * w, r, top, left: wide ? 0 : names };
    x += COUNT * w + gap;
    numberTable(c, { x, y: lower, cell, rows: COUNT, columns: SIZE, title: "Answer", color: color(1), decimals: 2, value: (i, j) => (now === 5 ? result.output[i * SIZE + j] : undefined) });
    if (now === 5) row(lower, x, x + SIZE * w);
    explain(now);
  }

  function explain(now) {
    const word = WORDS[chosen];
    const at = (table, i, n = SIZE) => [...table.slice(i * n, (i + 1) * n)];
    const weights = at(result.weights, chosen, COUNT);
    const best = weights.indexOf(Math.max(...weights));
    const other = WORDS[best];
    const [q, k] = [at(result.queries, chosen), at(result.keys, best)];
    const list = (numbers, decimals = 1) => numbers.map((n) => fixed(n, decimals)).join(", ");
    const score = open.scores[chosen * COUNT + best];
    const scaled = open.scaled[chosen * COUNT + best];
    const answer = at(result.output, chosen);
    say([
      "Each word has a query (what it looks for), a key (what it offers) and a value (what it passes on).",
      `Step 1: The query of “${word}” meets the key of every word. Equal directions give a high score.`,
      "Step 2: Divide by √2, because a key has 2 numbers. With long keys the scores would become too large.",
      causal.checked ? "Step 3: Close the later words with −∞, because a model that writes does not know them yet." : "Step 3: Nothing is closed. Each word may also look at later words.",
      "Step 4: Softmax makes shares of each row. They add up to 1, and a closed word gets 0.",
      `Step 5: The answer for “${word}” is the average of all values, with these shares.`,
    ][now]);
    const [a, b] = [live(word, "s2"), live(other, "s1")];
    show([
      `query of ${a} = (${list(q)}), key of ${b} = (${list(k)})`,
      `score of ${a} and ${b} = ${q.map((n, i) => `${fixed(n, 1)} · ${fixed(k[i], 1)}`).join(" + ")} = ${live(fixed(score))}`,
      `${fixed(score)} / √2 = ${live(fixed(scaled))}`,
      `scores of ${a}: ${at(result.scaled, chosen, COUNT).map((n) => (Number.isFinite(n) ? fixed(n) : "−∞")).join(", ")}`,
      `weight of ${b} = e<sup>${fixed(scaled)}</sup> / (${at(result.scaled, chosen, COUNT).filter(Number.isFinite).map((n) => `e<sup>${fixed(n)}</sup>`).join(" + ")}) = ${live(fixed(weights[best]))}`,
      `answer for ${a} = ${weights.map((n, j) => [n, j]).filter(([n]) => n > 0.005).map(([n, j]) => `${fixed(n)} · (${list(at(result.values, j))})`).join(" + ")} = ${live(`(${list(answer, 2)})`)}`,
    ][now]);
  }

  onDrag(canvas, (x, y) => {
    if (!place) return false;
    const start = y >= place.y ? place.y : place.top;
    const i = Math.floor((y - start) / place.r);
    if (i >= 0 && i < COUNT) chosen = i;
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    chosen = (chosen + step + COUNT) % COUNT;
    dirty = true;
  });

  fill();
  run();
  return {
    redraw() {
      fill();
      dirty = true;
    },
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
