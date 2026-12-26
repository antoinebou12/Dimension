// Two almost equal texts, and how their difference spreads over all bits, round by round.

import { View, colors, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { box, field, groups, write } from "../networks.js";

const BITS = 256;
const ROUNDS = 64;

export function mount(root, { sha256Changes, sha256Compress, sha256Padded, sha256Rounds, sha256Start }) {
  const bar = controls(root);
  const first = field(bar, "First text", "Meet me at 9 o'clock", () => build(), { wide: true, max: 55 });
  const second = field(bar, "Second text", "Meet me at 8 o'clock", () => build(), { wide: true, max: 55 });
  bar.button("Change another letter", () => {
    const letters = Array.from(first.value);
    if (!letters.length) return;
    // Steps through the text, so that the same clicks give the same texts.
    turn = (turn + 7) % letters.length;
    letters[turn] = letters[turn] === "x" ? "y" : "x";
    second.value = letters.join("");
    steps.restart();
    build();
  });
  const canvas = stage(root, "The 256 bits for each text, and the bits that differ");
  legend(root, [["ink", "Bit is 1"], ["s2", "Bit differs"]]);
  const steps = player(root, { label: "Round", interval: 0.12, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { input: "Different bits in the texts", now: "Different bits now", share: "Part of all 256", average: "Average over all single bits", range: "Fewest and most" });
  const chart = lineChart(root, { title: "Different bits after each round", x: "Round", y: "Bits", height: 210 });

  const view = new View(canvas, { flat: true });
  let turn = 0;
  let runs = [[], []];
  let counts = [];
  let dirty = true;

  const ones = (x) => {
    let n = 0;
    for (; x; x &= x - 1) n++;
    return n;
  };

  function build() {
    const [a, b] = [first, second].map((input) => sha256Padded(new TextEncoder().encode(input.value)));
    // Letters outside of ASCII need more bytes, so there can be a second block. This shows the first one.
    runs = [a, b].map((bytes) => {
      const block = bytes.slice(0, 64);
      return [...groups(sha256Rounds(sha256Start(), block), 8), Array.from(sha256Compress(sha256Start(), block))];
    });
    counts = runs[0].map((words, step) => words.reduce((sum, word, i) => sum + ones(word ^ runs[1][step][i]), 0));
    const changes = sha256Changes(new TextEncoder().encode(first.value));
    let [least, most, sum] = [BITS, 0, 0];
    for (const n of changes) [least, most, sum] = [Math.min(least, n), Math.max(most, n), sum + n];
    numbers.set({
      input: a.slice(0, 64).reduce((total, byte, i) => total + ones(byte ^ b[i]), 0),
      average: changes.length ? `${(sum / changes.length).toFixed(1)} bits` : "–",
      range: changes.length ? `${least} and ${most}` : "–",
    });
    steps.setMax(ROUNDS + 1);
    show();
  }

  function show() {
    dirty = true;
    if (!counts.length) return;
    const { step } = steps;
    numbers.set({ now: counts[step], share: `${Math.round((100 * counts[step]) / BITS)}%` });
    const start = counts.findIndex((n) => n > 0);
    if (start < 0) say("Both texts are equal, so all bits are equal. That is so on every computer.");
    else if (step < start) say(`The changed letter first comes into play in round ${start}. Until then, all words are equal.`);
    else if (step > ROUNDS) say(`The hashes differ in ${counts[step]} of 256 bits. Nothing in them shows that the texts are almost equal.`);
    else if (step === start) say(`Round ${step} reads the changed letter. Its difference is now in the words a and e.`);
    else if (counts[step] < 0.4 * BITS) say(`${step - start} ${step === start + 1 ? "round" : "rounds"} later, ${counts[step]} bits differ. Each round passes the difference on to more bits.`);
    else say(`${step - start} rounds later, ${counts[step]} bits differ. That is about half, as between two hashes that have nothing in common.`);
    chart.update({
      series: [
        { name: "Different", color: "s2", points: counts.map((n, i) => [i, n]) },
        { name: "Half", color: "muted", points: [[0, BITS / 2], [ROUNDS + 1, BITS / 2]], quiet: true },
      ],
      marker: step,
    });
  }

  const cellSize = () => Math.min(16, (canvas.clientWidth - 48) / 48);
  function fit() {
    canvas.style.height = `${Math.ceil(16 * cellSize()) + 44}px`;
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  function draw() {
    const c = view.context;
    const { step } = steps;
    const cell = cellSize();
    const gap = (view.width - 48 * cell) / 4;
    const top = Math.max(0, (view.height - 16 * cell - 44) / 2);
    view.clear();
    [runs[0][step], runs[1][step], runs[0][step].map((word, i) => word ^ runs[1][step][i])].forEach((words, k) => {
      const left = gap + k * (16 * cell + gap);
      write(c, ["First text", "Second text", "Different"][k], left + 8 * cell, top + 16, { size: 12, weight: 400, color: colors["ink-2"] });
      const color = k === 2 ? colors.s2 : colors.ink;
      for (let i = 0; i < BITS; i++) {
        const on = (words[i >> 5] >>> (31 - (i & 31))) & 1;
        box(c, left + (i & 15) * cell + 0.5, top + 30 + (i >> 4) * cell + 0.5, cell - 1, cell - 1, { fill: on ? color : fade(color, 0.09), radius: 0.15 * cell });
      }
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
