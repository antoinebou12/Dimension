// A word slides along a text until all letters fit. Four algorithms move it in different ways.

import { colors, fade, mix } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, legend, player, readouts } from "../ui.js";
import { box, bytesOf, field, groups, letters, setHeight, sheet, sign } from "../flat.js";

const METHODS = [["naive", "Try every place"], ["kmp", "Knuth-Morris-Pratt"], ["horspool", "Horspool"], ["rabinKarp", "Rabin-Karp"]];
const TEXTS = {
  english: ["a hash table is fast, a tree keeps the order, and a list is simple. which structure is best depends on the question", "structure"],
  dna: ["GATTAGATAGACCATTGATAGAACCAGATAGCATTAGATAGATAGATTACCAGA", "GATAGATT"],
  worst: [`${"a".repeat(47)}b`, "aaaaaaab"],
};
const CELL = 15;
const ROW = 62;

export function mount(root, { searchSteps }) {
  const method = choice(root, "Algorithm", METHODS, "naive", () => build(true));
  const bar = controls(root);
  const kind = bar.select("Text", [["english", "English"], ["dna", "DNA"], ["worst", "Worst case"], ["own", "Your own"]], "english", () => {
    if (TEXTS[kind.value]) [text.value, word.value] = TEXTS[kind.value];
    build(true);
  });
  const word = field(bar, "Word", { value: TEXTS.english[1], size: 14, max: 40, onInput: () => own() });
  const text = field(bar, "Text to search in", { value: TEXTS.english[0], rows: 2, max: 400, onInput: () => own() });
  const view = sheet(root, "The text, and below it the word at the place where the algorithm tries it", "low");
  legend(root, [["s3", "Letters are the same"], ["bad", "Letters are different"], ["s2", "Text letter that was compared, stronger if more often"]]);
  const steps = player(root, { label: "Step", interval: 0.12, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { compared: "Comparisons so far", untouched: "Letters not compared yet", place: "Found at place" });
  const chart = barChart(root, { title: "Comparisons until the end", format: String, onSelect: (i) => ((method.value = METHODS[i][0]), build(true)) });
  let run = null;
  let state = { at: Infinity };
  let dirty = true;

  function own() {
    kind.value = "own";
    build(false);
  }

  function build(play) {
    const [content, wanted] = [bytesOf(text.value), bytesOf(word.value)];
    const runs = METHODS.map(([id]) => {
      const [place, ...rest] = searchSteps(id, content, wanted);
      return { id, place: place - 1, steps: groups(Uint32Array.from(rest), 3) };
    });
    chart.update(runs.map(({ id, steps: all }, i) => ({ name: id === "kmp" ? "KMP" : METHODS[i][1], value: all.filter(([compare]) => compare).length, active: id === method.value })));
    run = { ...runs.find(({ id }) => id === method.value), text: content, word: wanted };
    state.at = Infinity;
    if (play) steps.restart();
    steps.setMax(run.steps.length, run.steps.length);
    dirty = true;
  }

  function replay(step) {
    if (step < state.at) state = { at: 0, start: 0, before: 0, tried: new Map(), seen: new Array(run.text.length).fill(0), compared: 0 };
    for (; state.at < step; state.at++) {
      const [compare, a, b] = run.steps[state.at];
      if (compare) {
        state.tried.set(b, run.text[a] === run.word[b]);
        state.seen[a]++;
        state.compared++;
      } else {
        Object.assign(state, { before: state.start, start: a, tried: new Map() });
      }
    }
  }

  const letter = (byte) => `“${sign(byte)}”`;

  function explain(step) {
    if (!run.word.length) return "Type a word.";
    if (run.word.length > run.text.length) return "The word is longer than the text.";
    if (!step) return "The search starts at the left end.";
    if (step === run.steps.length) return run.place >= 0 ? `Found at place ${run.place}, counted from 0.` : "The word is not in the text.";
    const [compare, a, b] = run.steps[step - 1];
    if (compare) return run.text[a] === run.word[b] ? `Both letters are ${letter(run.text[a])}.` : `${letter(run.text[a])} is not ${letter(run.word[b])}.`;
    const next = run.steps[step];
    const moved = a - state.before;
    if (run.id === "rabinKarp") return next?.[0] ? "The hash of this piece is the hash of the word. So it compares the letters to be sure." : "The hash of this piece is different, so the word cannot be here.";
    if (!moved) return "The word is at the left end of the text.";
    if (run.id === "kmp") return next?.[2] ? `The word moves by ${moved}. Its first ${next[2] === 1 ? "letter is" : `${next[2]} letters are`} known to fit, so it does not look at them again.` : `The word moves by ${moved}. Nothing that it knows fits here.`;
    if (run.id === "naive") return "The word moves by one letter and starts again.";
    const end = run.text[state.before + run.word.length - 1];
    return moved === run.word.length ? `${letter(end)} was above the end of the word. It is nowhere else in the word, so the word moves by its full length, ${moved}.` : `${letter(end)} was above the end of the word. The word moves by ${moved}, so that its own ${letter(end)} is there.`;
  }

  function draw() {
    const step = steps.step;
    replay(step);
    const c = view.context;
    const { text: content, word: wanted } = run;
    const columns = Math.max(4, Math.floor((view.width - 12) / CELL));
    const wide = (view.width - 12) / columns;
    const place = (at) => [6 + (at % columns) * wide, 6 + Math.floor(at / columns) * ROW];
    setHeight(view, Math.max(1, Math.ceil(content.length / columns)) * ROW + 4);
    view.clear();
    content.forEach((byte, at) => {
      const [x, y] = place(at);
      const seen = Math.min(1, state.seen[at] / 6);
      if (seen) box(c, x + 0.5, y, wide - 1, 24, { fill: fade(colors.s2, 0.18 + 0.6 * seen), radius: 3 });
      letters(c, sign(byte), x + wide / 2, y + 12, { size: 13, mono: true, weight: 500, color: byte === 32 ? fade(colors.muted, 0.5) : colors.ink });
    });
    if (step) {
      // Letters before the next comparison that were not compared here are known from before.
      const known = run.id === "kmp" ? Math.min(...state.tried.keys(), run.steps[step]?.[0] ? run.steps[step][2] : wanted.length) : 0;
      wanted.forEach((byte, i) => {
        const at = state.start + i;
        if (at >= content.length) return;
        const [x, y] = place(at);
        const same = state.tried.get(i);
        const fill = same === undefined ? (i < known && (state.tried.size || run.steps[step]?.[0]) ? fade(colors.s3, 0.35) : mix(colors.stage, colors.shape, 0.45)) : same ? colors.s3 : colors.bad;
        box(c, x + 0.5, y + 26, wide - 1, 24, { fill, radius: 3 });
        letters(c, sign(byte), x + wide / 2, y + 38, { size: 13, mono: true, weight: 700, color: same === undefined ? colors.ink : "#fff" });
      });
    }
    say(explain(step));
    numbers.set({
      compared: state.compared, untouched: `${state.seen.filter((n) => !n).length} of ${content.length}`,
      place: step === run.steps.length ? (run.place >= 0 ? run.place : "not there") : "–",
    });
  }

  build(true);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !view.dirty) return;
      draw();
      dirty = view.dirty = false;
    },
  };
}
