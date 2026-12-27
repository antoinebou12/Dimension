// Skip-gram learns an arrow for each word, live. Words with similar neighbors get similar arrows.

import { View, colors } from "../view.js";
import { barChart, lineChart } from "../chart.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { fixed, formula, fraction, live, onDrag, tone, write } from "../language.js";

const [SENTENCES, SIZE, SEED] = [3000, 16, 4];
const [RATE, LAST, EVERY] = [0.05, 12000, 25];
const TONES = ["s1", "s2", "s3", "word-4", "word-5", "word-6", "ink-2", "muted"];
const GROUPS = ["Animals", "People", "Food", "Colors", "Things", "Places", "What they do", "Small words"];

export function mount(root, wasm) {
  const { WordArrows, arrowWords, arrowGroups, dotProduct } = wasm;
  const names = arrowWords();
  const groups = arrowGroups();
  let model = null;

  const row = h("div", { class: "main-side" });
  root.append(row);
  const left = h("div");
  const right = h("div");
  row.append(left, right);
  const canvas = stage(left, "The arrows of all words, seen from the side that shows the most. Each word is a dot with its name.");
  canvas.classList.add("grab");
  legend(left, GROUPS.map((name, i) => [TONES[i], name]));
  const bars = barChart(right, { title: "Most similar words", format: (v) => v.toFixed(2), onSelect: (i) => {
    chosen = near[i].word;
    look();
  } });
  const chart = lineChart(right, { title: "Loss: lower is better", x: "Sentences", y: "Loss", height: 200 });
  const bar = controls(root);
  const button = bar.button("Pause", () => {
    running = !running;
    label();
  });
  bar.button("Start again", () => {
    running = true;
    reset();
  });
  const numbers = readouts(root, { read: "Sentences read", loss: "Loss of a pair", same: "Best match is in the same group", sample: "A sentence that it reads" });
  const box = h("div");
  root.append(box);
  const show = formula(box, `cos = ${fraction("<var>a</var> · <var>b</var>", "|<var>a</var>| · |<var>b</var>|")}`, [
    ["<var>a</var>, <var>b</var>", "arrows of two words, 16 numbers each"],
    ["|<var>a</var>|", "length of an arrow, the square root of a · a"],
    ["cos", "1 for the same direction, 0 for a right angle, −1 for opposite directions"],
  ]);

  const view = new View(canvas, { flat: true });
  let running = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let read = 0;
  let history = [];
  let recent = 0;
  let frame = [0, 0, 0, 0];
  let near = [];
  let chosen = names.indexOf("dog");
  let since = 0;
  let screen = [];
  let dirty = true;

  function label() {
    button.textContent = read >= LAST ? "Finished" : running ? "Pause" : "Train";
    button.disabled = read >= LAST;
  }

  function reset() {
    model?.free();
    model = new WordArrows(SENTENCES, SIZE, SEED);
    frame = [0, 0, 0, 0];
    read = recent = since = 0;
    history = [];
    label();
    look();
  }

  function look() {
    since = 0;
    const flat = model.nearest(chosen, 6);
    near = Array.from({ length: flat.length / 2 }, (_, i) => ({ word: flat[2 * i], cos: flat[2 * i + 1] }));
    bars.update(near.map(({ word, cos }) => ({ name: names[word], value: cos, color: TONES[groups[word]] })));
    // Six comparisons with an even chance each, before the model knows anything.
    const even = 6 * Math.log(2);
    chart.update({ series: [
      { name: "Even chance", quiet: true, points: [[0, even], [Math.max(500, read), even]] },
      { name: "Model", color: "s1", points: history.length ? history : [[0, even]] },
    ] });
    const good = names.filter((_, i) => groups[model.nearest(i, 1)[0]] === groups[i]).length;
    numbers.set({ read: read.toLocaleString("en"), loss: recent ? fixed(recent) : "not yet", same: `${good} of ${names.length} words`, sample: `“${model.sentence(read)}”` });
    const [a, b] = [model.arrow(chosen), model.arrow(near[0].word)];
    const size = (v) => Math.sqrt(dotProduct(v, v));
    show(`cos(${live(names[chosen], TONES[groups[chosen]])}, ${live(names[near[0].word], TONES[groups[near[0].word]])}) = ${fraction(fixed(dotProduct(a, b)), `${fixed(size(a))} · ${fixed(size(b))}`)} = ${live(fixed(near[0].cos))}`);
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const places = model.places();
    // The part of the view that has words. It follows slowly, so that the picture does not jump.
    const [xs, ys] = [0, 1].map((k) => names.map((_, i) => places[2 * i + k]));
    const goal = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    frame = frame.map((side, i) => side + (goal[i] - side) * (read ? 0.1 : 1));
    const [left, right, low, high] = frame;
    screen = names.map((_, i) => [
      16 + ((xs[i] - left) / (right - left)) * (width - 90),
      height - 16 - ((ys[i] - low) / (high - low)) * (height - 32),
    ]);
    const [x, y] = screen[chosen];
    near.slice(0, 3).forEach(({ word }) => {
      c.beginPath();
      c.moveTo(x, y);
      c.lineTo(...screen[word]);
      c.strokeStyle = colors.muted;
      c.lineWidth = 1.5;
      c.setLineDash([4, 4]);
      c.stroke();
      c.setLineDash([]);
    });
    const small = width < 420;
    names.forEach((_, i) => {
      c.beginPath();
      c.arc(...screen[i], i === chosen ? 8 : small ? 4 : 5, 0, 7);
      c.fillStyle = tone(TONES[groups[i]]);
      c.fill();
      if (i === chosen) {
        c.strokeStyle = colors.ink;
        c.lineWidth = 2;
        c.stroke();
      }
    });
    // Similar words end up in one place. Then their names stand below each other.
    const size = small ? 10.5 : 13;
    const taken = [];
    for (const i of [chosen, ...names.keys()].filter((k, at, all) => all.indexOf(k) === at)) {
      const [px, py] = screen[i];
      const font = `${i === chosen ? 700 : 500} ${size}px system-ui, sans-serif`;
      c.font = font;
      const w = c.measureText(names[i]).width;
      const free = (y) => y > size && y < height - 4 && !taken.some(([a, b, long]) => Math.abs(b - y) < size && a < px + 10 + w && px + 10 < a + long);
      const tries = [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6, -6].map((k) => py + size * 0.33 + k * size);
      const y = tries.find(free) ?? tries[0];
      taken.push([px + 10, y, w]);
      write(c, names[i], px + 10, y, { font });
    }
  }

  onDrag(canvas, (x, y) => {
    const distances = screen.map(([a, b]) => Math.hypot(a - x, b - y));
    chosen = distances.indexOf(Math.min(...distances));
    look();
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    chosen = (chosen + step + names.length) % names.length;
    look();
  });

  reset();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running && read < LAST) {
        // Slow enough to watch: a few sentences for each picture.
        const loss = model.learn(EVERY, RATE * (1 - read / LAST) + 0.005);
        read += EVERY;
        recent = recent ? recent + 0.1 * (loss - recent) : loss;
        if (read % 250 === 0) history.push([read, recent]);
        since += dt;
        if (since > 0.25 || read >= LAST) look();
        if (read >= LAST) label();
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
