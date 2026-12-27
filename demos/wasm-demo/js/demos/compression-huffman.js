// A Huffman tree grows from the letters of a text, and gives short codes to frequent letters.

import { colors, fade, mix } from "../view.js";
import { caption, controls, digits, h, legend, player, readouts } from "../ui.js";
import { box, bytesOf, field, groups, letters, setHeight, sheet, sign, stroke } from "../flat.js";

const TEXT = "the sheep sleeps in the seven seas";
const LEAF = 30;
const DOWN = 40;

export function mount(root, { huffmanJoins, huffmanCodes, byteEntropy, compressBytes }) {
  const input = field(controls(root), "Text", { value: TEXT, rows: 2, max: 400, onInput: () => build() });
  const view = sheet(root, "The Huffman tree: frequent letters are near the top");
  legend(root, [["s2", "The two that become one"], ["s1", "Their new parent"], ["shape", "Still waiting"]]);
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => show() });
  const say = caption(root);
  root.append(h("h3", {}, "The codes"));
  const list = h("ul", { class: "codes" });
  root.append(list, h("h3", {}, "The text in bits"));
  const strip = sheet(root, "The text, with the bits of each letter below it", "low");
  const numbers = readouts(root, {
    before: "Before, 8 bits per letter", after: "After", limit: "Limit from the entropy", average: "Bits per letter", file: "File with the table",
  });
  let text = new Uint8Array();
  let joins = [];
  let codes = new Map();
  let nodes = new Map();
  let dirty = true;

  const name = (part) => (part < 256 ? `“${sign(part)}”` : `the group with ${nodes.get(part).count}`);

  function build() {
    text = bytesOf(input.value);
    joins = groups(huffmanJoins(text), 3);
    codes = new Map(groups(huffmanCodes(text), 4).map(([byte, count, length, code]) => [byte, { count, bits: code.toString(2).padStart(length, "0") }]));
    layout();
    const rows = [...codes].sort(([a, x], [b, y]) => x.bits.length - y.bits.length || a - b);
    list.replaceChildren(...rows.map(([byte, { count, bits }]) => h("li", {}, h("b", {}, sign(byte)), h("span", {}, `${count} ×`), h("code", {}, bits))));
    const bits = text.reduce((sum, byte) => sum + codes.get(byte).bits.length, 0);
    const entropy = text.length ? byteEntropy(text) : 0;
    numbers.set({
      before: `${8 * text.length} bits`, after: `${bits} bits`, limit: `${digits(entropy * text.length, 4)} bits`,
      average: text.length ? `${digits(bits / text.length)} (limit ${digits(entropy)})` : "–",
      file: `${compressBytes("huffman", text).length} bytes instead of ${text.length}`,
    });
    steps.setMax(joins.length, joins.length);
    dirty = true;
  }

  /** Gives each node a place: the leaves from left to right, and the level from the length of the codes. */
  function layout() {
    nodes = new Map([...codes].map(([byte, { count }]) => [byte, { part: byte, count, children: [], step: 0, leaves: 1, high: 0 }]));
    joins.forEach(([a, b, count], i) => {
      const children = [nodes.get(a), nodes.get(b)].sort((x, y) => x.high - y.high);
      const node = { part: 256 + i, count, children, step: i + 1, high: 1 + children[1].high };
      for (const child of children) child.parent = node;
      nodes.set(256 + i, node);
    });
    const top = nodes.get(255 + joins.length) ?? [...nodes.values()][0];
    let leaf = 0;
    const walk = (node, level) => {
      node.level = level;
      for (const child of node.children) walk(child, level + 1);
      node.at = node.children.length ? (node.children[0].at + node.children[1].at) / 2 : leaf++;
    };
    if (top) walk(top, 0);
  }

  function show() {
    const step = steps.step;
    const join = joins[step - 1];
    if (!text.length) say("Type a text.");
    else if (!joins.length) say("There is only one letter. It still needs a code with one bit, so that the length of the text is clear.");
    else if (!join) say(`${codes.size} different letters. Each one waits with the number that says how often it appears.`);
    else say(`${step === 1 ? "The two rarest are" : "Now the two rarest are"} ${name(join[0])} and ${name(join[1])}. They become one group with ${join[2]}.${step === joins.length ? " Now there is only one group left, and the tree is done." : ""}`);
    dirty = true;
  }

  function drawTree() {
    const c = view.context;
    const step = steps.step;
    const wide = (view.width - 12) / Math.max(1, codes.size);
    const levels = Math.max(0, ...[...nodes.values()].map((node) => node.level));
    setHeight(view, 34 + levels * DOWN + 34);
    const place = (node) => [6 + (node.at + 0.5) * wide, 24 + node.level * DOWN];
    const shown = [...nodes.values()].filter((node) => node.step <= step);
    const now = nodes.get(255 + step);
    view.clear();
    for (const node of shown) for (const child of node.children) {
      stroke(c, [place(node), place(child)], node === now ? colors.s2 : colors.muted, node === now ? 2.5 : 1.4);
    }
    for (const node of shown) {
      const [x, y] = place(node);
      const joined = now?.children.includes(node);
      const waits = !(node.parent?.step <= step);
      const fill = joined ? colors.s2 : node === now ? colors.s1 : waits ? mix(colors.stage, colors.shape, 0.6) : mix(colors.stage, colors.shape, 0.2);
      const ink = joined || node === now ? "#fff" : colors.ink;
      if (node.children.length) {
        box(c, x - 13, y - 12, 26, 24, { fill, stroke: colors.muted, line: 1, radius: 12 });
        letters(c, String(node.count), x, y, { size: 12, color: ink });
      } else {
        const w = Math.min(LEAF, wide - 2);
        box(c, x - w / 2, y - 13, w, 38, { fill, stroke: colors.muted, line: 1 });
        letters(c, sign(node.part), x, y - 2, { size: Math.min(16, 0.9 * w), color: ink, mono: true });
        letters(c, String(node.count), x, y + 16, { size: Math.min(11, 0.65 * w), color: ink, weight: 400 });
      }
    }
  }

  function drawBits() {
    const c = strip.context;
    const [digit, high] = [7.2, 40];
    let [x, y] = [8, 6];
    const cells = [];
    for (const byte of text) {
      const { bits } = codes.get(byte);
      const w = Math.max(16, bits.length * digit + 7);
      if (x + w > strip.width - 6) [x, y] = [8, y + high];
      cells.push([byte, bits, x, y, w]);
      x += w + 2;
    }
    setHeight(strip, y + high + 2);
    strip.clear();
    const long = Math.max(...[...codes.values()].map(({ bits }) => bits.length));
    for (const [byte, bits, left, top, w] of cells) {
      box(c, left, top, w, high - 5, { fill: fade(colors.s1, 0.08 + (0.4 * bits.length) / long), radius: 3 });
      letters(c, sign(byte), left + w / 2, top + 10, { size: 13, mono: true });
      letters(c, bits, left + w / 2, top + 26, { size: 11, mono: true, weight: 400 });
    }
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !view.dirty && !strip.dirty) return;
      drawTree();
      drawBits();
      dirty = view.dirty = strip.dirty = false;
    },
  };
}
