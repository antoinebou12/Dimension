// A small GPT learns to write a story, live. It guesses the next letter of a text that it never sees.

import { View, colors, mix } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { block, fixed, formula, fraction, live, onDrag, readable } from "../language.js";
import { liveModel, newLiveModel, sign } from "../language-model.js";

const LAST = 2000;
const SHOWN = 300;
const START = "The ";
/** Steps after which a sample stays in the list. */
const KEEP = [0, 50, 100, 200, 400, 800, 1200, 1600, 2000];

export function mount(root, wasm) {
  let model = liveModel(wasm);
  const [vocabulary, , , , , weights] = model.sizes();
  // The unseen text starts in the middle of a sentence. Show it from the next line on.
  const unseen = model.unseenText();
  const passage = unseen.slice(unseen.indexOf("\n")).trimStart().slice(0, SHOWN);
  const offset = unseen.indexOf(passage);
  const pairs = model.pairLoss();
  const lines = wrapWords(passage);

  root.append(h("h3", {}, "The model guesses each letter of a text that it never learns from"));
  const canvas = stage(root, "A text in which each letter has a color for the probability that the model gave it", "low");
  canvas.classList.add("grab");
  const bar = controls(root);
  const button = bar.button("Pause", () => ((running = !running), label()));
  bar.button("Start again", () => {
    model = newLiveModel(wasm);
    running = true;
    reset();
  });
  const numbers = readouts(root, { weights: "Weights", step: "Step", read: "Letters read", loss: "Loss on the story", unseen: "Loss on the unseen text", right: "Typical probability of the right letter" });
  const box = h("div");
  root.append(box);
  const show = formula(box, "loss = average of −ln <var>p</var>", [["<var>p</var>", "probability that the model gave to the letter that really comes next"], ["ln", "natural logarithm: 0 for p = 1, and larger the smaller p is"]]);
  const step = h("div");
  root.append(step);
  const showStep = formula(step, `<var>w</var> ← <var>w</var> − <var>η</var> · (${fraction("<var>m</var>", "√<var>v</var>")} + 0.01 · <var>w</var>)`, [
    ["<var>w</var>", "one of the weights, here number 2,000"],
    ["<var>m</var>", "running average of its slopes"],
    ["<var>v</var>", "running average of its squared slopes"],
    ["<var>η</var>", "learning rate: small, then large, then small again"],
  ]);
  const row = h("div", { class: "pair" });
  root.append(row);
  const left = h("div");
  row.append(left);
  const chart = lineChart(left, { title: "Loss: lower is better", x: "Step", y: "Loss", height: 270 });
  const right = h("div");
  row.append(right);
  const samples = h("ol", { class: "samples", "data-value": "samples", "aria-live": "off" });
  right.append(h("h3", {}, `What it writes after “${START.trim()}”`), samples);

  const view = new View(canvas, { flat: true });
  let running = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let dirty = true;
  let guesses = [];
  let letter = 45;
  let recent = 0;
  let history;
  let kept;
  let since;
  let cells = [];
  /** What the model has guessed so far in the unseen text, or null while it is not reading. */
  let reading = null;

  function label() {
    button.textContent = model.steps >= LAST ? "Finished" : running ? "Pause" : "Train";
    button.disabled = model.steps >= LAST;
  }

  function reset() {
    history = { story: [], unseen: [] };
    kept = [];
    recent = 0;
    since = { look: 0, write: 9 };
    label();
    startLook();
  }

  /** The model reads the unseen text in the next frames, a few letters in each one. */
  function startLook() {
    since.look = 0;
    reading = [];
    model.startLook();
  }

  /** Shows the numbers after the model has read all of the unseen text. */
  function finishLook() {
    // Guess number `i` is for the letter after `i`, so this list is for the letters after the first.
    guesses = reading.slice(offset, offset + SHOWN);
    const unseen = reading.reduce((sum, p) => sum - Math.log(p), 0) / reading.length;
    reading = null;
    if (history.unseen.at(-1)?.[0] !== model.steps) {
      history.unseen.push([model.steps, unseen]);
      if (recent) history.story.push([model.steps, recent]);
    }
    const flat = (value) => [[0, value], [Math.max(100, model.steps), value]];
    chart.update({ series: [
      { name: "Guess", quiet: true, points: flat(Math.log(vocabulary)) },
      { name: "Count pairs", color: "s2", points: flat(pairs) },
      { name: "Story", color: "s1", points: history.story.length ? history.story : [[0, Math.log(vocabulary)]] },
      { name: "Unseen", color: "s3", points: history.unseen },
    ] });
    numbers.set({
      weights: weights.toLocaleString("en"),
      step: `${model.steps} of ${LAST}`,
      read: model.lettersRead.toLocaleString("en"),
      loss: recent ? fixed(recent) : "not yet",
      unseen: fixed(unseen),
      right: `${Math.round(100 * Math.exp(-unseen))}%`,
    });
    const [before, m, v, rate, after] = model.lastChange();
    showStep(v
      ? `${live(fixed(after, 5), "s1")} = ${fixed(before, 5)} − ${fixed(rate, 5)} · (${fraction(fixed(m, 5), fixed(v, 5))} + 0.01 · ${fixed(before, 3)})`
      : "The first step comes after four pieces of text.");
    dirty = true;
  }

  function sample() {
    since.write = 0;
    const entry = { step: model.steps, text: START + model.write(START, 110, 0.6, model.steps + 1) };
    if (kept.length && kept.at(-1).loose) kept.pop();
    const goal = KEEP.filter((step) => step <= model.steps).at(-1);
    entry.loose = kept.some((k) => k.goal === goal);
    if (!entry.loose) entry.goal = goal;
    kept.push(entry);
    samples.replaceChildren(...[...kept].reverse().map(({ step, text }) =>
      h("li", {}, h("b", {}, `Step ${step}`), h("span", {}, text.replaceAll("\n", " ")))));
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    // The largest letters with which all lines fit.
    let size = 24;
    let placed;
    do {
      size -= 0.5;
      placed = lines(Math.floor((width - 16) / (size * 0.66)));
    } while (placed.rows * size * 1.55 > height - 14 && size > 6);
    const [w, l] = [size * 0.66, size * 1.55];
    c.font = `${size}px ui-monospace, "Cascadia Code", Menlo, monospace`;
    c.textAlign = "center";
    cells = placed.cells.map(([column, line], i) => {
      const [x, y] = [8 + column * w, 7 + line * l];
      const p = guesses[i - 1] ?? 0;
      const fill = mix(colors.stage, colors.s1, p);
      c.fillStyle = fill;
      c.fillRect(x, y, w + 0.4, l - 3);
      c.fillStyle = readable(fill);
      if (passage[i] !== " " || i === letter) c.fillText(sign(passage[i]), x + w / 2, y + l * 0.62);
      if (i === letter) block(c, x - 1, y - 1, w + 2, l - 1, { stroke: colors.s2, line: 3 });
      return [x, y, w, l];
    });
    if (!guesses.length) return;
    const p = guesses[letter - 1];
    const before = passage.slice(Math.max(0, letter - 14), letter).replaceAll("\n", " ");
    show(`After “…${before}”, the right letter “${sign(passage[letter])}” got <var>p</var> = ${live(fixed(p, 3), "s2")}, so its loss is −ln ${fixed(p, 3)} = ${live(fixed(-Math.log(p)), "s2")}`);
  }

  onDrag(canvas, (x, y) => {
    const found = cells.findIndex(([left, top, w, l]) => x >= left && x < left + w && y >= top && y < top + l);
    if (found > 0) letter = found;
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    letter = Math.max(1, Math.min(passage.length - 1, letter + step));
    dirty = true;
  });

  reset();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      // One kind of work for each frame, for about 8 ms.
      const end = performance.now() + 8;
      if (reading?.length === unseen.length - 1) {
        finishLook();
      } else if (reading) {
        do reading.push(...model.look(8));
        while (reading.length < unseen.length - 1 && performance.now() < end);
      } else if (since.write > 2) {
        sample();
      } else if (running && model.steps < LAST) {
        let start;
        let now = performance.now();
        do {
          start = now;
          const loss = model.study();
          recent = recent ? recent + 0.02 * (loss - recent) : loss;
          now = performance.now();
          // Another piece only if at least half of it still fits.
        } while (now + (now - start) / 2 < end && model.steps < LAST);
        since.look += dt;
        since.write += dt;
        if (KEEP.includes(model.steps) && !kept.some((k) => k.goal === model.steps)) since.write = 9;
        if (since.look > 0.7 || model.steps >= LAST) startLook();
        if (model.steps >= LAST) label();
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}

/** Breaks a text into lines at its spaces. Returns the column and line of each letter. */
function wrapWords(text) {
  const words = text.split(/(?<=[ \n])/);
  return (columns) => {
    const cells = [];
    let [x, y] = [0, 0];
    for (const word of words) {
      if (x > 0 && x + word.trimEnd().length > columns) [x, y] = [0, y + 1];
      for (const _ of word) cells.push([x++, y]);
    }
    return { cells, rows: y + 1 };
  };
}
