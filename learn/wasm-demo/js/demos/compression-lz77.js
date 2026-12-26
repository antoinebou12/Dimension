// LZ77 writes “go back 34, copy 11” instead of letters that were there before.

import { colors, fade } from "../view.js";
import { caption, choice, controls, legend, player, readouts } from "../ui.js";
import { box, bytesOf, field, groups, head, letters, pointer, setHeight, sheet, sign } from "../flat.js";

const TEXTS = {
  words: ["Repeated words", "the red car and the blue car, the red bike and the blue bike, the blue bus and the red car"],
  run: ["One letter", "no".padEnd(60, "o")],
  none: ["No repeats", "quick brown foxes jump over lazy dogs"],
};
const HIGH = 34;

export function mount(root, { lzTokens, compressBytes }) {
  choice(root, "Text", Object.entries(TEXTS).map(([id, [name]]) => [id, name]), "words", (id) => {
    input.value = TEXTS[id][1];
    steps.restart();
    build();
  });
  const input = field(controls(root), "Text", { value: TEXTS.words[1], rows: 2, max: 600, onInput: () => build() });
  const view = sheet(root, "The text: plain letters are gray, and copies are blue", "low");
  legend(root, [["muted", "Plain letter"], ["s1", "Copy"], ["s2", "The current copy"], ["s3", "Where it copies from"]]);
  const steps = player(root, { label: "Token", interval: 0.35, onChange: () => ((hovered = -1), show()) });
  const say = caption(root);
  const numbers = readouts(root, { letters: "Letters", plain: "Plain letters", copies: "Copies", size: "Size" });
  let text = new Uint8Array();
  let tokens = [];
  let hovered = -1;
  let columns = 1;
  let wide = 14;
  let dirty = true;

  function build() {
    text = bytesOf(input.value);
    tokens = groups(lzTokens(text), 3).map(([start, distance, length]) => ({ start, distance, length }));
    const copies = tokens.filter((token) => token.distance).length;
    numbers.set({ letters: text.length, plain: tokens.length - copies, copies, size: `${text.length} → ${compressBytes("lz77", text).length} bytes` });
    steps.setMax(tokens.length, tokens.length);
    show();
  }

  function show() {
    const token = tokens[hovered >= 0 ? hovered : steps.step - 1];
    const quote = (from, size) => `“${[...text.subarray(from, from + size)].map(sign).join("").replaceAll("␣", " ")}”`;
    if (!text.length) say("Type a text.");
    else if (!token) say("Nothing is written yet.");
    else if (!token.distance) say(`${quote(token.start, 1)} is a plain letter. From here, there is no copy of at least 4 letters.`);
    else {
      const loops = token.length > token.distance;
      say(`Go back ${token.distance}, copy ${token.length}: ${quote(token.start, token.length)}.${loops ? " This is longer than the way back, so it also copies letters that it has just written." : ""}`);
    }
    dirty = true;
  }

  const place = (at) => [6 + (at % columns) * wide, 6 + Math.floor(at / columns) * HIGH];

  /** Boxes around a part of the text, one for each row. */
  function area(from, size, options) {
    for (let at = from; at < from + size;) {
      const end = Math.min(from + size, (Math.floor(at / columns) + 1) * columns);
      const [x, y] = place(at);
      box(view.context, x + 0.5, y, (end - at) * wide - 1, HIGH - 8, options);
      at = end;
    }
  }

  function draw() {
    const c = view.context;
    wide = 14;
    columns = Math.max(1, Math.floor((view.width - 12) / wide));
    wide = (view.width - 12) / columns;
    setHeight(view, Math.max(1, Math.ceil(text.length / columns)) * HIGH + 6);
    view.clear();
    const shown = tokens.slice(0, steps.step);
    for (const { start, distance, length } of shown) if (distance) area(start, length, { fill: fade(colors.s1, 0.25) });
    const now = tokens[hovered >= 0 ? hovered : steps.step - 1];
    if (now) {
      area(now.start, now.length, { fill: fade(colors.s2, 0.35), stroke: colors.s2, line: 2 });
      if (now.distance) area(now.start - now.distance, now.length, { stroke: colors.s3, line: 2.5 });
    }
    const written = shown.length ? shown.at(-1).start + shown.at(-1).length : 0;
    text.forEach((byte, at) => {
      const [x, y] = place(at);
      const color = at >= written ? fade(colors.muted, 0.45) : colors.ink;
      letters(c, sign(byte), x + wide / 2, y + (HIGH - 8) / 2, { size: 13, mono: true, weight: 500, color: byte === 32 ? fade(colors.muted, 0.4) : color });
    });
    if (!now?.distance) return;
    const [ax, ay] = place(now.start);
    const [bx, by] = place(now.start - now.distance);
    const [from, to] = [[ax + wide / 2, ay], [bx + wide / 2, by]];
    const lift = ay === by ? Math.min(16, 6 + 0.1 * (ax - bx)) : 0;
    const middle = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2 - 2 * lift];
    c.beginPath();
    c.moveTo(...from);
    c.quadraticCurveTo(...middle, ...to);
    c.strokeStyle = colors.s2;
    c.lineWidth = 2;
    c.stroke();
    head(c, middle, to, colors.s2, 8);
  }

  view.canvas.addEventListener("pointermove", (event) => {
    const [x, y] = pointer(view, event);
    const at = Math.floor((y - 6) / HIGH) * columns + Math.floor((x - 6) / wide);
    const found = tokens.slice(0, steps.step).findIndex(({ start, distance, length }) => distance && at >= start && at < start + length);
    if (found === hovered) return;
    hovered = found;
    show();
  });
  view.canvas.addEventListener("pointerleave", () => {
    if (hovered < 0) return;
    hovered = -1;
    show();
  });

  build();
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
