// A chain of letters that learns from a text and writes a new one.

import { View, colors, fade } from "../view.js";
import { label } from "../plot.js";
import { controls, h, readouts, stage } from "../ui.js";

const STORY = `There was an old lighthouse on the north side of the island. Every evening, the keeper climbed the stairs, cleaned the glass and lit the lamp. The light went around and around, and the ships far out on the water knew where the rocks were. In the winter the wind was loud, and the waves threw white water against the windows. Then the keeper sat near the stove, drank hot tea and wrote in the big book what the weather was like. He wrote about the rain, the snow, the birds and the whales that passed in the spring. One night the lamp went out. The keeper heard a ship, and the ship was near. There was no time to find the fault. So he took the small lamp from the kitchen, ran up the stairs again, and held it in front of the great glass. The small light became a long white line over the dark water. The ship turned, slowly, and went past the rocks. In the morning the captain came to the island in a little boat. He brought bread, fresh fruit and a new lamp. They sat together on the stairs in the sun and talked about the weather, the sea and the light. The captain asked if the keeper was not alone out there. The keeper thought about it for a while. Then he showed him the big book with all the storms and all the birds and all the ships that had passed in the night. Somebody has to write it down, he said, and somebody has to keep the light. `;
const MOST = 600;
const show = (letters) => letters.replaceAll(" ", "␣");

export function mount(root, { MarkovWriter }) {
  const canvas = stage(root, "The last letters, and bars for the letters that can follow, with the one that was drawn", "low");
  const written = h("p", { class: "written", "aria-live": "off" });
  root.append(written);
  const bar = controls(root);
  const order = bar.slider("Letters to remember", { min: 1, max: 4, value: 2 }, () => restart());
  const speed = bar.slider("Letters per second", { min: 1, max: 60, value: 6 });
  const run = bar.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
  });
  bar.button("One letter", () => {
    running = false;
    run.textContent = "Go on";
    write();
  });
  bar.button("Another text", () => {
    seed += 1;
    restart();
  });
  const numbers = readouts(root, { states: "States in the text", letters: "Letters in the text", choices: "Letters that can follow now" });
  const source = h("textarea", { id: "markov-source", rows: 5, oninput: () => restart() });
  source.value = STORY;
  root.append(h("div", { class: "control" }, h("label", { for: "markov-source" }, "The text to learn from. Paste your own here"), source));

  const view = new View(canvas, { flat: true });
  let writer = null;
  let out = "";
  let last = null;
  let seed = 1;
  let running = true;
  let wait = 0;
  let dirty = true;

  function restart() {
    writer?.free();
    writer = null;
    last = null;
    out = "";
    const text = source.value.replace(/\s+/g, " ");
    try {
      writer = new MarkovWriter(text, order.value, seed);
      out = writer.state;
      numbers.set({ states: writer.states.toLocaleString("en-US"), letters: [...text].length.toLocaleString("en-US") });
      write();
    } catch {
      numbers.set({ states: "–", letters: "0", choices: "–" });
    }
    running = true;
    run.textContent = "Pause";
    dirty = true;
  }

  function write() {
    if (!writer) return;
    const [state, letters, counts] = [writer.state, [...writer.letters()], [...writer.counts()]];
    const drawn = writer.write();
    const rows = letters.map((letter, i) => ({ letter, count: counts[i] })).sort((a, b) => b.count - a.count);
    last = { state, rows, drawn, total: counts.reduce((a, b) => a + b, 0) };
    out += drawn;
    numbers.set({ choices: rows.length });
    dirty = true;
  }

  function draw() {
    view.clear();
    written.replaceChildren();
    if (!last) {
      label(view.context, 16, 30, "Write or paste a text with a few letters.");
      return;
    }
    const c = view.context;
    const { state, rows, drawn, total } = last;
    // The text so far, with the letters that count for the next one.
    const letters = [...out];
    const keep = letters.length - 1 - order.value;
    written.append(letters.slice(0, keep).join(""), h("mark", {}, letters.slice(keep, -1).join("")), h("b", {}, letters.at(-1)));

    label(c, 16, 26, `After “${show(state)}”, the text goes on with`, { light: true, color: colors.muted });
    const wide = view.width - 32;
    // One line that all letters share. A random place on it picks the letter.
    let x = 16;
    rows.forEach(({ letter, count }) => {
      const size = (wide * count) / total;
      const chosen = letter === drawn;
      c.fillStyle = chosen ? colors.s2 : fade(colors.s1, 0.55);
      c.fillRect(x, 38, Math.max(1, size - 1.5), 26);
      if (size > 14) label(c, x + size / 2, 56, show(letter), { align: "center" });
      x += size;
    });
    // The same as bars, for the most frequent letters.
    const shown = rows.slice(0, Math.max(6, Math.floor(wide / 46)));
    if (!shown.some((row) => row.letter === drawn)) shown[shown.length - 1] = rows.find((row) => row.letter === drawn);
    const [top, bottom] = [92, view.height - 28];
    const step = Math.min(60, wide / shown.length);
    shown.forEach(({ letter, count }, i) => {
      const chosen = letter === drawn;
      const tall = ((bottom - top) * count) / rows[0].count;
      const left = 16 + i * step;
      c.fillStyle = chosen ? colors.s2 : fade(colors.s1, 0.55);
      c.fillRect(left, bottom - tall, step * 0.72, tall);
      label(c, left + step * 0.36, bottom - tall - 6, `${Math.round((100 * count) / total)}%`, { align: "center", light: true, color: colors.muted });
      label(c, left + step * 0.36, bottom + 19, show(letter), { align: "center", color: chosen ? colors.s2 : colors.ink, size: 15 });
    });
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running && writer && out.length < MOST) {
        wait += dt;
        for (; wait > 1 / speed.value; wait -= 1 / speed.value) write();
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
