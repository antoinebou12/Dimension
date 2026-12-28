// Type a text and see its tokens and their numbers.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";
import { WORD_COLORS, block, examples, flow, onDrag, pieceText, textField, tone, write } from "../language.js";
import { NOTES } from "../language-texts.js";

const TEXTS = [
  ["English", "The fish swims down the river to the sea."],
  ["French", "Le poisson descend la rivière jusqu'à la mer."],
  ["Japanese", "魚は川を下って海へ行く。"],
  ["Emoji", "🐟🐈🌙 and 👩‍🌾"],
  ["Code", "for (let i = 0; i < 10; i++) { sum += i; }"],
  ["Numbers", "3.14159 × 2024 = 6358.58"],
];

export function mount(root, { TextTokenizer }) {
  const learned = NOTES.map(([, text]) => text).join("\n");
  const field = textField(root, "Your text", TEXTS[0][1], () => encode(), { lines: 2, max: 240 });
  examples(root, TEXTS, (text) => {
    field.value = text;
    encode();
  });
  const canvas = stage(root, "The tokens of the text as boxes, each with its number", "low");
  canvas.classList.add("grab");
  const say = caption(root);
  const bar = controls(root);
  const merges = bar.slider("Pairs that the tokenizer has learned", { min: 0, max: 600, step: 10, value: 400 }, () => train());
  const numbers = readouts(root, { letters: "Letters", bytes: "Bytes", tokens: "Tokens", mean: "Bytes for each token", back: "Decoded text is the same" });
  root.append(h("p", { class: "note" }, `It has learned from the ${NOTES.length} short texts of the search page, ${learned.length.toLocaleString("en")} letters, all in English.`));

  const view = new View(canvas, { flat: true });
  let tokenizer = null;
  let tokens = [];
  let pieces = [];
  let chosen = 2;
  let boxes = [];
  let dirty = true;

  function train() {
    tokenizer?.free();
    tokenizer = new TextTokenizer(learned, 256 + merges.value);
    encode();
  }

  function encode() {
    const text = field.value;
    tokens = [...tokenizer.encode(text)];
    pieces = tokens.map((token) => tokenizer.piece(token));
    chosen = Math.max(0, Math.min(chosen, tokens.length - 1));
    const bytes = pieces.reduce((sum, piece) => sum + piece.length, 0);
    numbers.set({
      letters: [...text].length,
      bytes,
      tokens: tokens.length,
      mean: tokens.length ? (bytes / tokens.length).toFixed(2) : "no token",
      back: tokenizer.decode(Uint32Array.from(tokens)) === text ? "yes" : "no",
    });
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const names = pieces.map(pieceText);
    let size = 36;
    let placed;
    let widths;
    do {
      size -= 1;
      const small = Math.max(8, size * 0.55);
      c.font = `${size}px system-ui, sans-serif`;
      const wide = names.map((name) => c.measureText(name).width);
      c.font = `${small}px system-ui, sans-serif`;
      widths = tokens.map((token, i) => Math.max(wide[i], c.measureText(token).width) + size * 0.4);
      placed = flow(widths, width - 20, 3);
    } while (placed.lines * size * 2.6 > height - 12 && size > 7);
    const small = Math.max(8, size * 0.55);
    boxes = placed.places.map(([x, line], i) => {
      const [left, y, w, tall] = [10 + x, 8 + line * size * 2.6, widths[i], size * 2.4];
      const token = tokens[i];
      block(c, left, y, w, tall, {
        fill: token < 256 ? fade(colors.shape, 0.35) : fade(tone(WORD_COLORS[token % WORD_COLORS.length]), 0.32),
        stroke: i === chosen ? colors.ink : undefined, line: 2,
      });
      write(c, names[i], left + w / 2, y + size * 1.15, { align: "center", edge: false, font: `${size}px system-ui, sans-serif` });
      write(c, String(token), left + w / 2, y + size * 1.25 + small, { align: "center", edge: false, color: colors["ink-2"], font: `${small}px system-ui, sans-serif` });
      return [left, y, w, tall];
    });
    if (!tokens.length) {
      say("Type something.");
      return;
    }
    const [token, piece] = [tokens[chosen], pieces[chosen]];
    const hex = [...piece].map((byte) => byte.toString(16).toUpperCase().padStart(2, "0")).join(" ");
    say(token < 256
      ? `Token ${token} is the single byte ${hex}${piece[0] < 128 ? `, the letter “${pieceText(piece)}”` : ", only a part of a letter"}. The tokenizer never learned to join it here.`
      : `Token ${token} is “${pieceText(piece)}”, ${piece.length} bytes: ${hex}. It is number ${token - 255} of the pairs that the tokenizer has learned.`);
  }

  onDrag(canvas, (x, y) => {
    const found = boxes.findIndex(([left, top, w, tall]) => x >= left && x < left + w && y >= top && y < top + tall);
    if (found >= 0) chosen = found;
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    chosen = Math.max(0, Math.min(tokens.length - 1, chosen + step));
    dirty = true;
  });

  train();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
