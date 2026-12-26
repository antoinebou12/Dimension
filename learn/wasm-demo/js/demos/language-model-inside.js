// Looks inside of the small GPT: where each head looks, and how the next letter is picked.

import { View, colors, mix } from "../view.js";
import { barChart } from "../chart.js";
import { choice, controls, h, readouts, stage } from "../ui.js";
import { block, examples, fixed, formula, fraction, live, onDrag, readable, textField, write } from "../language.js";
import { liveModel, sign, trainedModel } from "../language-model.js";

const TEXTS = ["The old woman ", "The cat sat on the ", "The wind said to the ", "So the cat took the "];

export function mount(root, wasm) {
  const { samplerProbabilities, drawFrom } = wasm;
  const source = choice(root, "Model", [["trained", "After 1,600 steps"], ["live", "From the demo above"]], "trained", () => read());
  const field = textField(root, "Text", TEXTS[0], () => read(), { max: 200 });
  examples(root, TEXTS.map((text) => [text.trim(), text]), (text) => {
    field.value = text;
    read();
  });

  root.append(h("h3", {}, "Where each head looks"));
  const canvas = stage(root, "One row for each head. The color says how much it looks at each letter of the text.", "low");
  canvas.classList.add("grab");
  const note = h("p", { class: "note" });
  root.append(note);

  root.append(h("h3", {}, "The next letter"));
  const bar = controls(root);
  const temperature = bar.slider("Temperature", { min: 0, max: 2, step: 0.05, value: 0.7, format: (v) => v.toFixed(2) }, () => choose());
  const k = bar.slider("Top-k", { min: 0, max: 20, value: 0, format: (v) => (v ? `best ${v}` : "all") }, () => choose());
  const p = bar.slider("Top-p", { min: 0.05, max: 1, step: 0.05, value: 1, format: (v) => (v < 1 ? v.toFixed(2) : "all") }, () => choose());
  const next = bar.button("Write one letter", () => type(1));
  bar.button("Write 40 letters", () => (waiting = 40));
  const strip = stage(root, "The probabilities side by side from 0 to 1, with a line at the random number", "strip");
  strip.classList.add("wide-strip");
  const row = h("div", { class: "pair" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const bars = barChart(left, { title: "Probability of each letter", format: (v) => `${(100 * v).toFixed(1)}%` });
  const numbers = readouts(right, { possible: "Letters that can come", random: "Random number", picked: "It picks" });
  const show = formula(right, `<var>p</var> = ${fraction("e<sup><var>s</var> / <var>T</var></sup>", "sum of e<sup><var>s</var> / <var>T</var></sup> of all letters")}`,
    [["<var>s</var>", "score of the letter, from the model"], ["<var>T</var>", "temperature"], ["<var>p</var>", "probability of the letter"]]);

  const view = new View(canvas, { flat: true });
  const line = new View(strip, { flat: true });
  let model = null;
  let letters = [];
  let scores = [];
  let probabilities = [];
  let shapes = [];
  let text = "";
  let chosen = 0;
  let written = 0;
  let waiting = 0;
  let pause = 0;
  let dirty = true;

  /** Always the same random numbers, spread evenly from 0 to 1. */
  const random = () => (0.35 + written * 0.6180339887) % 1;

  function read() {
    model = source.value === "live" ? liveModel(wasm) : ready;
    if (!model) return;
    letters = [...model.letters()];
    const [, context, , heads, blocks] = model.sizes();
    // Leave out what the model has never seen.
    const known = [...field.value].filter((letter) => letters.includes(letter)).slice(-context);
    text = known.length ? known : [" "];
    scores = model.scoresAfter(text.join(""));
    shapes = Array.from({ length: blocks * heads }, (_, i) =>
      ({ name: `Block ${Math.floor(i / heads) + 1}, head ${(i % heads) + 1}`, table: model.attentionOf(Math.floor(i / heads), i % heads) }));
    chosen = text.length - 1;
    choose();
  }

  function choose() {
    if (!model) return;
    probabilities = samplerProbabilities(Float32Array.from(scores), temperature.value, k.value, p.value);
    const order = letters.map((_, i) => i).sort((a, b) => scores[b] - scores[a]).slice(0, 10);
    const pick = drawFrom(probabilities, random());
    bars.update(order.map((i) => ({
      name: `“${sign(letters[i])}”`, value: probabilities[i] || NaN, empty: "dropped", active: i === pick,
    })));
    numbers.set({ possible: probabilities.filter((q) => q > 0).length, random: fixed(random()), picked: `“${sign(letters[pick])}”` });
    const [best, t] = [order[0], temperature.value];
    show(t > 0
      ? `“${sign(letters[best])}”: ${fraction(`e<sup>${fixed(scores[best], 1)} / ${t.toFixed(2)}</sup>`, "sum of all")} = ${live(fixed(samplerProbabilities(Float32Array.from(scores), t, 0, 1)[best], 3))}${k.value || p.value < 1 ? `, and ${live(fixed(probabilities[best], 3))} without the dropped letters` : ""}`
      : `At temperature 0, the best letter “${sign(letters[best])}” always wins.`);
    dirty = true;
  }

  function type(count) {
    for (let i = 0; i < count && model; i++) {
      field.value += letters[drawFrom(probabilities, random())];
      written += 1;
      if (field.value.length > 190) field.value = field.value.slice(-150);
      read();
    }
  }

  /** The attention of all heads for one letter, one row of cells for each head. */
  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    if (!model) return;
    const count = text.length;
    const name = width > 520 ? 118 : 26;
    const fit = Math.floor((width - name - 12) / 11);
    const from = Math.max(0, Math.min(chosen - Math.floor(fit / 2), count - fit));
    const shown = Math.min(fit, count - from);
    const w = Math.min(24, (width - name - 12) / shown);
    const rows = shapes.length;
    const tall = (height - 46) / rows;
    for (let i = 0; i < shown; i++) {
      const at = from + i;
      write(c, sign(text[at]), name + (i + 0.5) * w, 24, { align: "center", edge: false, color: at === chosen ? colors.s2 : colors.ink, font: `${at === chosen ? 700 : 400} ${Math.min(17, w * 1.25)}px ui-monospace, Menlo, monospace` });
    }
    shapes.forEach(({ name: title, table }, r) => {
      const y = 36 + r * tall + (r >= rows / 2 ? 6 : 0);
      write(c, width > 520 ? title : `${title[6]}.${title.at(-1)}`, 6, y + tall / 2 + 4, { edge: false, color: colors.muted, font: "12px system-ui, sans-serif" });
      for (let i = 0; i < shown; i++) {
        const share = table[chosen * count + from + i];
        const later = from + i > chosen;
        c.fillStyle = later ? colors.stage : mix(colors.stage, colors.s1, Math.min(1, 0.04 + share));
        c.fillRect(name + i * w, y, w - 1, tall - 2);
        if (share > 0.095 && w > 17) write(c, String(Math.round(100 * share)), name + (i + 0.5) * w - 0.5, y + tall / 2 + 4, { align: "center", edge: false, color: readable(mix(colors.stage, colors.s1, share)), font: "10px system-ui, sans-serif" });
      }
    });
    block(c, name + (chosen - from) * w - 1.5, 6, w + 2, height - 12, { stroke: colors.s2, line: 2 });
    cell = { name, from, w, shown };
    note.textContent = `The row of a head shows where “${sign(text[chosen])}” looks (100% in each row). Click a letter to ask from there. A letter can never look to the right.`;
  }
  let cell = null;

  function drawStrip() {
    const { context: c, width, height } = line;
    line.clear();
    let x = 0;
    probabilities.forEach((q, i) => {
      if (!q) return;
      const w = q * width;
      c.fillStyle = mix(colors["seq-0"], colors.s1, Math.min(1, 0.15 + q));
      c.fillRect(x, 0, Math.max(0.5, w - 1), height);
      if (w > 14) write(c, sign(letters[i]), x + w / 2, height / 2 + 5, { align: "center", edge: false, color: readable(c.fillStyle) });
      x += w;
    });
    c.fillStyle = colors.s2;
    c.fillRect(random() * width - 1.5, 0, 3, height);
  }

  onDrag(canvas, (x) => {
    if (!cell) return false;
    const i = Math.floor((x - cell.name) / cell.w);
    if (i >= 0 && i < cell.shown) chosen = cell.from + i;
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    chosen = Math.max(0, Math.min(text.length - 1, chosen + step));
    dirty = true;
  });

  let ready = null;
  next.disabled = true;
  trainedModel(wasm).then((loaded) => {
    ready = loaded;
    next.disabled = false;
    read();
  });
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      pause += dt;
      if (waiting && pause > 0.12) {
        pause = 0;
        waiting -= 1;
        type(1);
      }
      if (dirty || view.dirty || line.dirty) {
        draw();
        drawStrip();
      }
      dirty = view.dirty = line.dirty = false;
    },
  };
}
