// Naive Bayes: every word of a message pushes the decision to one side.

import { View, colors } from "../view.js";
import { h, legend, readouts, stage } from "../ui.js";
import { block, examples, fixed, formula, fraction, live, onDrag, textField, write } from "../language.js";
import { MESSAGES, NEW_MESSAGES } from "../language-texts.js";

const NAMES = ["Advertisement", "Friend"];

export function mount(root, { MessageSorter, wordsOf }) {
  const sorter = new MessageSorter();
  for (const [kind, text] of MESSAGES) sorter.learn(text, kind);

  const field = textField(root, "Message", NEW_MESSAGES[2], () => sort(), { max: 90 });
  examples(root, NEW_MESSAGES, (text) => {
    field.value = text;
    sort();
  });
  const canvas = stage(root, "One bar for each word. It pushes to the left for a message from a friend and to the right for an advertisement.");
  canvas.classList.add("grab");
  legend(root, [["s2", "Pushes to advertisement"], ["s1", "Pushes to friend"]]);
  const numbers = readouts(root, { verdict: "Verdict", probability: "Probability of an advertisement", sum: "Sum of all pushes", unknown: "Unknown words" });
  const box = h("div");
  root.append(box);
  const show = formula(box,
    `push = ln ${fraction("(count in advertisements + 1) / (<var>n</var><sub>1</sub> + <var>V</var>)", "(count in messages of friends + 1) / (<var>n</var><sub>2</sub> + <var>V</var>)")} &emsp; <var>p</var> = 1 / (1 + e<sup>−sum</sup>)`, [
      ["<var>n</var><sub>1</sub>, <var>n</var><sub>2</sub>", "number of words in all advertisements, and in all messages of friends"],
      ["<var>V</var>", "number of different words"],
      ["<var>p</var>", "probability of an advertisement"],
    ]);
  const lists = h("div", { class: "message-lists" }, ...NAMES.map((name, kind) =>
    h("div", {}, h("b", {}, `${name}: learned from`), h("ul", {}, ...MESSAGES.filter(([k]) => k === kind).map(([, text]) => h("li", {}, text))))));
  root.append(h("details", {}, h("summary", {}, `Show the ${MESSAGES.length} messages that it has learned from`), lists));

  const view = new View(canvas, { flat: true });
  let words = [];
  let pushes = [];
  let chosen = 0;
  let place = null;
  let dirty = true;

  function sort() {
    words = sorter.knownWords(field.value).slice(0, 14);
    pushes = [...sorter.pushes(field.value)].slice(0, 14);
    const most = Math.max(...pushes.map(Math.abs));
    chosen = Math.max(0, pushes.findIndex((push) => Math.abs(push) === most));
    dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    // Both kinds have equally many examples, so the sum starts at zero.
    const sums = [0];
    for (const push of pushes) sums.push(sums.at(-1) + push);
    const sum = sums.at(-1);
    const reach = Math.max(3, ...sums.map(Math.abs)) * 1.12;
    const line = Math.min(34, (height - 74) / (words.length + 1));
    const top = 40;
    const x = (value) => width / 2 + (value / reach) * (width / 2 - 12);
    write(c, "← friend", 12, 20, { edge: false, color: colors.s1 });
    write(c, "advertisement →", width - 12, 20, { edge: false, color: colors.s2, align: "right" });
    c.fillStyle = colors.muted;
    c.fillRect(width / 2 - 0.5, 28, 1, height - 36);
    place = { top, line };
    words.forEach((word, i) => {
      const y = top + i * line;
      const [a, b] = [x(sums[i]), x(sums[i + 1])];
      if (i === chosen) block(c, 4, y, width - 8, line, { fill: colors.mid });
      c.fillStyle = colors.muted;
      c.fillRect(b - 0.5, y + line * 0.2, 1, line);
      block(c, Math.min(a, b), y + line * 0.18, Math.max(2, Math.abs(b - a)), line * 0.64, { fill: pushes[i] > 0 ? colors.s2 : colors.s1 });
      // The word stands on the side where the bar comes from, so that it is never on the bar.
      const label = `${word} ${pushes[i] > 0 ? "+" : ""}${fixed(pushes[i])}`;
      const rightward = pushes[i] > 0;
      write(c, label, a + (rightward ? -8 : 8), y + line * 0.64, { align: rightward ? "right" : "left", font: `${i === chosen ? 700 : 500} ${Math.min(13, line * 0.6)}px system-ui, sans-serif` });
    });
    const y = top + words.length * line + 6;
    block(c, Math.min(x(0), x(sum)), y + line * 0.1, Math.max(2, Math.abs(x(sum) - x(0))), line * 0.8, { fill: sum > 0 ? colors.s2 : colors.s1 });
    write(c, `sum ${sum > 0 ? "+" : ""}${fixed(sum)}`, x(0) + (sum > 0 ? -8 : 8), y + line * 0.66, { align: sum > 0 ? "right" : "left", font: "700 13px system-ui, sans-serif" });

    const p = sorter.probability(field.value);
    const all = wordsOf(field.value);
    const unknown = [...new Set(all.filter((word) => !words.includes(word)))];
    numbers.set({
      verdict: words.length ? NAMES[p > 0.5 ? 0 : 1] : "no idea",
      probability: `${fixed(100 * p, 1)}%`,
      sum: fixed(sum),
      unknown: unknown.length ? unknown.join(", ") : "none",
    });
    const word = words[chosen];
    if (!word) {
      show("No word of this message is in the examples.");
      return;
    }
    const [k1, k2, n1, n2, v] = sorter.countsOf(word);
    show(`push of ${live(word, pushes[chosen] > 0 ? "s2" : "s1")} = ln ${fraction(`(${k1} + 1) / (${n1} + ${v})`, `(${k2} + 1) / (${n2} + ${v})`)} = ${live(fixed(pushes[chosen]), pushes[chosen] > 0 ? "s2" : "s1")} &emsp; <var>p</var> = 1 / (1 + e<sup>${fixed(-sum)}</sup>) = ${live(fixed(p, 3))}`);
  }

  onDrag(canvas, (_, y) => {
    if (!place) return false;
    chosen = Math.max(0, Math.min(words.length - 1, Math.floor((y - place.top) / place.line)));
    dirty = true;
    return true;
  });
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const step = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (!step) return;
    e.preventDefault();
    chosen = Math.max(0, Math.min(words.length - 1, chosen + step));
    dirty = true;
  });

  sort();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
