// The 80 bytes of the first Bitcoin block, field by field, and their hash next to the target.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, hexByte, hexBytes, hexLong, hexReversed, place, write } from "../networks.js";

const HEADER = "01000000" + "00".repeat(32) + "3ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a" + "29ab5f49ffff001d1dac2b7c";
const COLUMNS = 16;
const FIELDS = [
  { name: "Version", start: 0, size: 4, color: "muted", say: (v) => `Version ${v.number}. It says which rules the block follows.` },
  { name: "Hash of the block before", start: 4, size: 32, color: "s1", say: () => "32 zero bytes, because there is no block before the first one. In all other blocks, this is the link that makes the chain." },
  { name: "Merkle root", start: 36, size: 32, color: "s2", say: () => "One hash that stands for all transactions in the block. If one of them changes, this number changes too." },
  { name: "Time", start: 68, size: 4, color: "s3", say: (v) => `${v.number.toLocaleString("en")} seconds since 1970. That is ${new Date(1000 * v.number).toLocaleString("en-GB", { timeZone: "UTC", dateStyle: "long", timeStyle: "medium" })} in world time.` },
  { name: "Target in short form", start: 72, size: 4, color: "low", say: (v) => `${hexLong(v.number)}. The first byte is the length of the number, here ${v.number >>> 24} bytes. The other three are its first bytes. All following bytes are zero.` },
  { name: "Nonce", start: 76, size: 4, color: "ink", say: (v) => `${v.number.toLocaleString("en")}. This is the number that somebody found by trying. It has no other meaning.` },
];

export function mount(root, { blockDifficulty, blockIsSolved, blockTarget, blockWork, doubleSha256 }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "The 80 bytes of the header, and below them the hash and the target");
  const side = h("div");
  split.append(side);
  const title = h("h3", { "data-value": "field" });
  const meaning = h("p", { "data-value": "meaning" });
  meaning.style.minHeight = "6em";
  const raw = h("p", { class: "mono", "data-value": "raw" });
  raw.style.minHeight = "3em";
  side.append(title, meaning, raw);
  legend(root, FIELDS.map(({ name, color }) => [color, name]));
  const steps = player(root, { label: "Field", interval: 2, onChange: () => show() });
  const digest = h("p", { class: "mono", "data-value": "genesis" });
  root.append(h("h3", {}, "Hash of the 80 bytes, back to front"), digest);
  const numbers = readouts(root, { solved: "Hash small enough", work: "Tries needed on average", difficulty: "Difficulty" });
  const say = caption(root);
  const bar = controls(root);
  bar.button("Add 1 to the nonce", () => add(76));
  bar.button("Add 1 second", () => add(68));
  bar.button("Original", () => {
    bytes = original.slice();
    show();
  });

  const view = new View(canvas, { flat: true });
  const original = Uint8Array.from(HEADER.match(/../g), (pair) => parseInt(pair, 16));
  let bytes = original.slice();
  let hash = new Uint8Array(32);
  let target = new Uint8Array(32);
  let dirty = true;

  const read = (at) => new DataView(bytes.buffer, bytes.byteOffset).getUint32(at, true);

  function add(at) {
    new DataView(bytes.buffer, bytes.byteOffset).setUint32(at, read(at) + 1, true);
    steps.go(FIELDS.findIndex((field) => field.start === at) + 1);
  }

  function show() {
    dirty = true;
    hash = doubleSha256(bytes).toReversed();
    target = blockTarget(read(72));
    const solved = blockIsSolved(bytes);
    digest.textContent = hexBytes(hash);
    numbers.set({ solved: solved ? "yes" : "no", work: blockWork(read(72)).toLocaleString("en"), difficulty: blockDifficulty(read(72)) });
    say(solved
      ? "This is the famous first hash. Our code computes it here from the 80 bytes, and it is smaller than the target."
      : "One small change, and the hash is a completely different number. It is far too large, so nobody would accept this block.");
    const field = FIELDS[steps.step - 1];
    if (!field) {
      title.textContent = "The whole header";
      meaning.textContent = "80 bytes in six fields. They stand for a whole block, no matter how large it is. Step through the fields, or click one.";
      raw.textContent = "";
      return;
    }
    const part = bytes.slice(field.start, field.start + field.size);
    title.textContent = field.name;
    meaning.textContent = field.say({ number: field.size === 4 ? read(field.start) : 0 });
    raw.textContent = field.size === 4 ? `${hexBytes(part)}, with the lowest byte first` : hexReversed(part);
  }

  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    const { left, w, height } = layout();
    const [column, row] = [Math.floor((x - left) / w), Math.floor((y - 8) / height)];
    const at = row * COLUMNS + column;
    if (column < 0 || column >= COLUMNS || row < 0 || at >= bytes.length) return;
    steps.go(FIELDS.findIndex((field) => at < field.start + field.size) + 1);
  });
  canvas.style.cursor = "pointer";

  function layout() {
    const left = 30;
    return { left, w: (canvas.clientWidth - left - 10) / COLUMNS, height: 32, small: 22, first: 8 + 5 * 32 + 30, second: 8 + 5 * 32 + 30 + 2 * 22 + 28 };
  }

  function fit() {
    canvas.style.height = `${layout().second + 2 * layout().small + 12}px`;
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  function draw() {
    const c = view.context;
    const { left, w, height, small, first, second } = layout();
    const chosen = FIELDS[steps.step - 1];
    view.clear();
    const size = Math.min(13, 0.62 * w);
    bytes.forEach((byte, i) => {
      const field = FIELDS.find((f) => i < f.start + f.size);
      const [x, y] = [left + (i % COLUMNS) * w, 8 + Math.floor(i / COLUMNS) * height];
      const on = field === chosen;
      const color = colors[field.color];
      box(c, x + 1, y + 1, w - 2, height - 2, { fill: on ? color : fade(color, 0.22), stroke: byte !== original[i] ? colors.bad : undefined, width: 2.5, radius: 3 });
      write(c, hexByte(byte), x + w / 2, y + height / 2 + 0.5, { size, mono: true, color: on ? colors.stage : colors.ink });
      if (i % COLUMNS === 0) write(c, String(i), left - 8, y + height / 2, { size: 11, weight: 400, align: "right", color: colors.muted });
    });
    // The first byte where the two numbers differ decides which one is smaller.
    const decides = hash.findIndex((byte, i) => byte !== target[i]);
    [["Hash", hash, first], ["Target: the hash must not be larger", target, second]].forEach(([name, number, top]) => {
      write(c, name, left, top - 11, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
      number.forEach((byte, i) => {
        const [x, y] = [left + (i % COLUMNS) * w, top + Math.floor(i / COLUMNS) * small];
        const color = i === decides ? (hash[i] < target[i] ? colors.good : colors.bad) : colors.shape;
        box(c, x + 1, y + 1, w - 2, small - 2, { fill: fade(color, i === decides ? 1 : 0.35), radius: 3 });
        write(c, hexByte(byte), x + w / 2, y + small / 2 + 0.5, { size, mono: true, weight: 400, color: i === decides ? "#ffffff" : byte ? colors.ink : colors.muted });
      });
    });
  }

  steps.setMax(FIELDS.length);
  show();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
