// Byte pair encoding learns its tokens: count the pairs, join the most frequent one, repeat.

import { View, colors, fade } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, h, player, readouts, stage } from "../ui.js";
import { WORD_COLORS, block, flow, formula, live, pieceText, tone, write } from "../language.js";

const TEXTS = {
  river: "The river runs and the river sings. The rain runs into the river, and the river runs into the sea. The sun warms the sea, and the sea sends the rain. So the rain runs into the river again.",
  small: "aaabdaaabac",
  fish: "Fresh fish, fried fish, small fish and big fish: the fisher finds fish, the fisher fries fish, and the fisher sells fish at the fish market.",
};
const MOST = 60;

export function mount(root, { TokenTraining }) {
  const text = choice(root, "Text", [["river", "A text about rain"], ["fish", "A text about fish"], ["small", "aaabdaaabac"]], "river", () => build(true));
  const row = h("div", { class: "main-side" });
  root.append(row);
  const left = h("div");
  row.append(left);
  const canvas = stage(left, "The text, cut into tokens. New tokens have colors.");
  const steps = player(left, { label: "Step", interval: 0.9, onChange: () => (dirty = true) });
  const right = h("div");
  row.append(right);
  const bars = barChart(right, { title: "Most frequent pairs", format: String });
  const say = caption(root);
  const numbers = readouts(root, { tokens: "Tokens in the text", vocabulary: "Different tokens", mean: "Bytes for each token", size: "Size of the text" });
  const box = h("div");
  root.append(box);
  const show = formula(box, "tokens after = tokens before − pairs joined &emsp; size = tokens · ⌈log<sub>2</sub> <var>V</var>⌉ / 8", [
    ["<var>V</var>", "number of different tokens, 256 at the start"],
    ["⌈log<sub>2</sub> <var>V</var>⌉", "bits for each token, so that every token has its own number"],
  ]);

  const view = new View(canvas, { flat: true });
  let states = [];
  let dirty = true;

  /** Runs the whole training once and keeps what each step needs, so that going back is free. */
  function build(again = false) {
    const training = new TokenTraining(TEXTS[text.value]);
    const bytes = training.tokens().length;
    const name = (token) => pieceText(training.piece(token));
    states = [];
    let joined = null;
    do {
      const tokens = [...training.tokens()];
      const flat = training.bestPairs(8);
      const pairs = Array.from({ length: flat.length / 3 }, (_, i) => {
        const [a, b, count] = flat.slice(3 * i, 3 * i + 3);
        return { name: `${name(a)} + ${name(b)}`, count };
      });
      states.push({ tokens, names: tokens.map(name), pairs, joined, bytes, vocabulary: training.vocabulary });
      const step = training.step();
      joined = step.length ? { name: name(step[3]), left: name(step[0]), right: name(step[1]), count: step[2], token: step[3] } : null;
    } while (joined && states.length <= MOST);
    training.free();
    if (again) steps.restart();
    steps.setMax(states.length - 1);
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const { tokens, names, pairs, joined, bytes, vocabulary } = states[steps.step];
    // The largest letters with which the text fits.
    let size = 34;
    let placed;
    let widths;
    do {
      size -= 1;
      c.font = `${size}px ui-monospace, "Cascadia Code", Menlo, monospace`;
      const letter = c.measureText("m").width;
      widths = names.map((name) => [...name].length * letter + size * 0.24);
      placed = flow(widths, width - 20, 2);
    } while (placed.lines * size * 1.7 > height - 16 && size > 7);
    placed.places.forEach(([x, line], i) => {
      const token = tokens[i];
      const y = 10 + line * size * 1.7;
      const color = token < 256 ? fade(colors.shape, 0.35) : fade(tone(WORD_COLORS[token % WORD_COLORS.length]), 0.32);
      block(c, 10 + x, y, widths[i], size * 1.45, { fill: color, stroke: joined?.token === token ? colors.ink : undefined, line: 2 });
      write(c, names[i], 10 + x + widths[i] / 2, y + size * 1.02, { align: "center", edge: false, font: `${size}px ui-monospace, "Cascadia Code", Menlo, monospace` });
    });

    bars.update(pairs.map(({ name, count }, i) => ({ name, value: count, active: i === 0 && count > 1 })));
    const bits = Math.ceil(Math.log2(vocabulary));
    const now = Math.ceil((tokens.length * bits) / 8);
    numbers.set({
      tokens: tokens.length,
      vocabulary,
      mean: (bytes / tokens.length).toFixed(2),
      size: `${now} of ${bytes} bytes`,
    });
    if (!joined) {
      say(`At the start, every byte is a token. The pair “${pairs[0].name}” is there most often, so it is the first to be joined.`);
      show(`tokens = ${live(tokens.length)} &emsp; size = ${tokens.length} · ${bits} / 8 = ${live(now)} bytes`);
    } else {
      const before = states[steps.step - 1].tokens.length;
      const last = steps.step === states.length - 1;
      say(`“${joined.left}” and “${joined.right}” were neighbors ${joined.count} times. Now they are the token ${joined.token}, “${joined.name}”.${last ? (pairs[0]?.count > 1 ? " The demo stops here." : " No pair is there twice, so the training ends.") : ""}`);
      show(`tokens after = ${before} − ${before - tokens.length} = ${live(tokens.length)} &emsp; size = ${tokens.length} · ${bits} / 8 = ${live(now)} bytes`);
    }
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
