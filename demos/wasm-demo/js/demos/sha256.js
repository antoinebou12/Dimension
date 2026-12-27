// SHA-256 step by step: the block, the 64 words it becomes, and the eight words that they mix.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, field, groups, hexBytes, hexLong, write } from "../networks.js";

const NAMES = "abcdefgh";
const ROUNDS = 64;
/** A new word of the schedule adds the words that are this far back. */
const SOURCES = [2, 7, 15, 16];

export function mount(root, { sha256Compress, sha256Constants, sha256Digest, sha256Padded, sha256Rounds, sha256Schedule, sha256Start }) {
  const bar = controls(root);
  const text = field(bar, "Text", "abc", () => build(), { wide: true, max: 200 });
  const part = bar.slider("Block", { min: 1, max: 1, value: 1 }, () => build());
  const canvas = stage(root, "The bytes of the block, the 64 words made from it, and the eight words that change in each round");
  legend(root, [["s1", "The text"], ["s2", "New in this round"], ["s3", "Length of the text in bits"], ["muted", "Filling and older words"]]);
  const steps = player(root, { label: "Round", interval: 0.35, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { length: "Text", blocks: "Blocks", word: "Word of this round (W)", constant: "Constant of this round (K)" });
  const digest = h("p", { class: "mono", "data-value": "digest" });
  root.append(h("h3", {}, "SHA-256 of the text"), digest);

  const view = new View(canvas, { flat: true });
  const constants = sha256Constants();
  let block = new Uint8Array(64);
  let used = 0;
  let count = 1;
  let words = [];
  let states = [];
  let dirty = true;

  function build() {
    const data = new TextEncoder().encode(text.value);
    const padded = sha256Padded(data);
    count = padded.length / 64;
    part.input.max = count;
    part.input.disabled = count === 1;
    part.value = Math.min(part.value, count);
    const at = part.value - 1;
    let start = sha256Start();
    for (let i = 0; i < at; i++) start = sha256Compress(start, padded.slice(64 * i, 64 * (i + 1)));
    block = padded.slice(64 * at, 64 * (at + 1));
    used = data.length - 64 * at;
    words = Array.from(sha256Schedule(block));
    states = groups(sha256Rounds(start, block), 8);
    states.push(Array.from(sha256Compress(start, block)));
    digest.textContent = hexBytes(sha256Digest(data));
    numbers.set({ length: `${data.length} bytes`, blocks: count });
    steps.setMax(ROUNDS + 1);
    show();
  }

  function show() {
    dirty = true;
    if (!states.length) return;
    const { step } = steps;
    const mixing = step >= 1 && step <= ROUNDS;
    numbers.set({ word: mixing ? hexLong(words[step - 1]) : "–", constant: mixing ? hexLong(constants[step - 1]) : "–" });
    if (step === 0) say(part.value === 1 ? "The words a to h start with fixed numbers. The block is ready: the text, one bit, zeros, and the length." : "The words a to h start with the result of the block before.");
    else if (step <= 16) say(`Round ${step} takes the next four bytes of the block. It mixes them with a constant and all eight words into a new a and a new e. The others move down by one.`);
    else if (step <= ROUNDS) say(`Round ${step} takes a word that is made of four earlier ones, which are marked. So each bit of the text comes back again and again.`);
    else say(part.value === count ? "At the end, the words from the start are added. Side by side, the eight words are the result." : "At the end, the words from the start are added. The next block goes on with them.");
  }

  /** Two columns where there is room, and one on a phone. */
  function layout() {
    const width = canvas.clientWidth;
    const wide = width >= 640;
    const perRow = wide ? 32 : 16;
    const bytes = { x: 12, y: 24, w: (width - 24) / perRow, h: 19, perRow };
    const below = bytes.y + (64 / perRow) * bytes.h + 30;
    if (wide) {
      const cell = Math.floor((0.36 * width) / 32);
      const schedule = { x: 34, y: below, w: cell, h: 5 };
      const x = schedule.x + 32 * cell + 62;
      return { bytes, schedule, state: { x, y: below, w: (width - x - 86) / 32, h: 24, gap: 5, more: 0, hex: true }, height: below + 64 * 5 + 12 };
    }
    const state = { x: 28, y: below, w: (width - 40) / 32, h: 13, gap: 4, more: 8, hex: false };
    const lower = below + 11 * (state.h + state.gap) + state.more + 34;
    return { bytes, state, schedule: { x: 28, y: lower, w: state.w, h: 3 }, height: lower + 64 * 3 + 10 };
  }

  function fit() {
    canvas.style.height = `${layout().height}px`;
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  const bit = (word, i) => (word >>> (31 - i)) & 1;

  function row(c, word, { x, y, w, h: height }, color, digit) {
    for (let i = 0; i < 32; i++) {
      const on = bit(word, i);
      box(c, x + i * w + 0.5, y, w - 1, height, { fill: on ? color : fade(color, 0.14), radius: 2 });
      if (digit) write(c, String(on), x + (i + 0.5) * w, y + height / 2 + 0.5, { size: 11, mono: true, weight: 400, color: on ? colors.stage : colors.muted });
    }
  }

  function draw() {
    const c = view.context;
    const { step } = steps;
    const { bytes, schedule, state } = layout();
    view.clear();
    const title = (words, x, y) => write(c, words, x, y, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });

    title(`Block ${part.value} of ${count}: 64 bytes`, bytes.x, 11);
    for (let i = 0; i < 64; i++) {
      const [x, y] = [bytes.x + (i % bytes.perRow) * bytes.w, bytes.y + Math.floor(i / bytes.perRow) * bytes.h];
      const color = i < used ? colors.s1 : i === used ? colors.ink : part.value === count && i >= 56 ? colors.s3 : colors.muted;
      const now = step >= 1 && step <= 16 && i >> 2 === step - 1;
      box(c, x + 1, y + 1, bytes.w - 2, bytes.h - 2, { fill: now ? colors.s2 : fade(color, 0.2), radius: 2 });
      write(c, hexBytes([block[i]]), x + bytes.w / 2, y + bytes.h / 2 + 0.5, { size: 11, mono: true, color: now ? "#ffffff" : colors.ink });
    }

    const now = step - 1;
    title("The 64 words made from it", schedule.x, schedule.y - 12);
    const sources = new Set(now >= 16 && now < ROUNDS ? SOURCES.map((back) => now - back) : []);
    words.forEach((word, t) => {
      const color = t === now ? colors.s2 : sources.has(t) ? colors.ink : t < 16 ? colors.s1 : colors.muted;
      c.globalAlpha = t <= now || step === 0 ? 1 : 0.3;
      c.fillStyle = color;
      for (let i = 0; i < 32; i++) {
        if (bit(word, i)) c.fillRect(schedule.x + i * schedule.w, schedule.y + t * schedule.h, schedule.w - 0.6, schedule.h - 0.6);
      }
      c.globalAlpha = 1;
      if (t === now || sources.has(t)) box(c, schedule.x - 9, schedule.y + t * schedule.h, 5, schedule.h - 0.6, { fill: color, radius: 1 });
      if (t % 16 === 0) write(c, String(t), schedule.x - 13, schedule.y + (t + 0.5) * schedule.h, { size: 10, align: "right", weight: 400, color: colors.muted });
    });

    const mixing = step >= 1 && step <= ROUNDS;
    const place = (i) => ({ ...state, y: state.y + i * (state.h + state.gap) + (i > 2 ? state.more : 0) });
    title(mixing ? `Goes into round ${step}` : "Goes into the round", state.x, state.y - 12);
    [["W", words[now], colors.s2], ["K", constants[now], colors.muted]].forEach(([name, word, color], i) => {
      const at = place(i);
      write(c, name, state.x - 13, at.y + state.h / 2 + 0.5, { size: 13, color: mixing ? colors.ink : colors.muted });
      row(c, mixing ? word : 0, at, color, state.hex && mixing);
      if (state.hex && mixing) write(c, hexLong(word), state.x + 32 * state.w + 8, at.y + state.h / 2 + 0.5, { size: 12, mono: true, align: "left", weight: 400 });
    });
    const label = step === 0 ? "The eight words at the start" : mixing ? `The eight words after round ${step}` : "The eight words plus the ones from the start";
    title(label, state.x, place(3).y - 12);
    states[step].forEach((word, i) => {
      const at = place(3 + i);
      const fresh = (mixing && (i === 0 || i === 4)) || step > ROUNDS;
      write(c, NAMES[i], state.x - 13, at.y + state.h / 2 + 0.5, { size: 13 });
      row(c, word, at, fresh ? colors.s2 : colors["ink-2"], state.hex);
      if (state.hex) write(c, hexLong(word), state.x + 32 * state.w + 8, at.y + state.h / 2 + 0.5, { size: 12, mono: true, align: "left", weight: fresh ? 600 : 400 });
    });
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
