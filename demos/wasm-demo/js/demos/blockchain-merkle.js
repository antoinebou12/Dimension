// A Merkle tree with a few entries, and the short proof that one of them is inside.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, groups, hexBytes, place, segment, write } from "../networks.js";

const MOST = 8;
const NAMES = "ABCDEFGH";

export function mount(root, { doubleSha256, merkleProof, merkleRows, merkleVerify }) {
  const canvas = stage(root, "A tree of hashes. The entries are at the bottom, and the root is at the top");
  legend(root, [["s2", "Entry and what follows from it"], ["s3", "The proof"], ["muted", "Not needed"], ["bad", "Does not fit"]]);
  const steps = player(root, { label: "Step", interval: 1.2, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const count = bar.slider("Entries", { min: 2, max: MOST, value: 7 }, () => build());
  const chosen = bar.slider("Entry to prove", { min: 1, max: MOST, value: 3, format: (v) => NAMES[v - 1] }, () => build());
  const changed = bar.toggle("Lie about this entry", false, () => build());
  const twice = bar.toggle("Write the last entry twice", false, () => build());
  const numbers = readouts(root, { hashes: "Hashes in the proof", bytes: "Bytes in the proof", root: "Root in the block", result: "Entry proved" });

  const view = new View(canvas, { flat: true });
  let rows = [];
  let proof = [];
  let path = [];
  let dirty = true;

  const hashOf = (text) => Array.from(doubleSha256(new TextEncoder().encode(text)));
  const above = (left, right) => Array.from(doubleSha256(Uint8Array.from([...left, ...right])));
  const index = () => chosen.value - 1;

  function build() {
    if (chosen.value > count.value) chosen.value = count.value;
    const names = Array.from({ length: count.value }, (_, i) => `Entry ${NAMES[i]}`);
    if (twice.checked && names.length < MOST) names.push(names.at(-1));
    const entries = names.map(hashOf);
    const flat = groups(merkleRows(Uint8Array.from(entries.flat())), 32);
    rows = [];
    for (let start = 0, size = entries.length; start < flat.length; size = Math.ceil(size / 2)) {
      rows.push(flat.slice(start, start + size));
      start += size;
    }
    proof = groups(merkleProof(Uint8Array.from(entries.flat()), index()), 32);
    // What someone computes who only has the entry and the proof.
    let hash = hashOf(changed.checked ? "Another entry" : names[index()]);
    path = [hash];
    proof.forEach((other, level) => {
      hash = (index() >> level) & 1 ? above(other, hash) : above(hash, other);
      path.push(hash);
    });
    const good = merkleVerify(Uint8Array.from(rows.at(-1)[0]), Uint8Array.from(path[0]), index(), Uint8Array.from(proof.flat()));
    numbers.set({ hashes: proof.length, bytes: 32 * proof.length, root: hexBytes(rows.at(-1)[0].slice(0, 4)), result: good ? "yes" : "no" });
    fit();
    steps.setMax(proof.length + 1);
    show();
  }

  function show() {
    dirty = true;
    if (!path.length) return;
    const { step } = steps;
    const name = NAMES[index()];
    const good = hexBytes(path.at(-1)) === hexBytes(rows.at(-1)[0]);
    if (step === 0) say(`Someone claims that entry ${name} is in the block. You only have the root, which is ${hexBytes(rows.at(-1)[0].slice(0, 2))}… here.`);
    else if (step <= proof.length) say(`Take the hash that you have, and number ${step} of the proof next to it. Hash both together to get one row higher.`);
    else if (good) say(`The result is the root. So entry ${name} is in the block, and you did not need any other entry.`);
    else say("The result is not the root, so the claim is false. Nobody can find a proof that fits to it.");
  }

  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    const { width, rowHeight, bottom } = layout();
    const at = Math.floor((x - 8) / width);
    if (Math.abs(y - bottom) < rowHeight / 2 && at >= 0 && at < count.value) {
      chosen.value = at + 1;
      build();
    }
  });
  canvas.style.cursor = "pointer";

  function layout() {
    const rowHeight = 62;
    const levels = Math.max(1, rows.length - 1);
    // In the middle, also when the tree has fewer rows.
    const top = 24 + Math.max(10, (canvas.clientHeight - levels * rowHeight - 60) / 2);
    return { width: (canvas.clientWidth - 16) / MOST, rowHeight, bottom: top + levels * rowHeight };
  }

  function fit() {
    // The height for the largest tree, so that nothing jumps.
    canvas.style.height = `${34 + 3 * 62 + 46}px`;
  }
  new ResizeObserver(fit).observe(canvas);

  function draw() {
    const c = view.context;
    const { step } = steps;
    const { width, rowHeight, bottom } = layout();
    // A node stands above the middle of all places that it could cover.
    const at = (level, i) => [8 + width * ((i + 0.5) * 2 ** level), bottom - level * rowHeight];
    const w = Math.min(86, width - 5);
    const label = (hash) => hexBytes(hash.slice(0, w > 60 ? 4 : 2));
    view.clear();
    rows.forEach((row, level) => {
      if (level + 1 === rows.length) return;
      for (let i = 0; i < row.length + (row.length % 2); i++) {
        const [x, y] = at(level, i);
        const [u, v] = at(level + 1, i >> 1);
        const real = i < row.length;
        const used = step > level && i >> 1 === index() >> (level + 1);
        segment(c, x, y - 13, u, v + 13, used ? colors.ink : colors.shape, used ? 2.5 : 1.5, real ? [] : [4, 4]);
      }
    });
    rows.forEach((row, level) => {
      const own = index() >> level;
      const isRoot = level + 1 === rows.length;
      for (let i = 0; i < row.length + (isRoot ? 0 : row.length % 2); i++) {
        const [x, y] = at(level, i);
        const real = i < row.length;
        let [text, color] = [label(row[Math.min(i, row.length - 1)]), colors.muted];
        let strong = false;
        if (i === own && level <= Math.min(step, rows.length - 1)) {
          text = label(path[level]);
          color = text === label(row[i]) ? colors.s2 : colors.bad;
          strong = true;
        } else if (i === (own ^ 1) && !isRoot) {
          color = colors.s3;
          strong = step > level;
        }
        box(c, x - w / 2, y - 14, w, 28, { fill: colors.stage, radius: 5 });
        box(c, x - w / 2, y - 14, w, 28, { fill: fade(color, strong ? 1 : 0.18), stroke: real ? color : undefined, width: 1.5, radius: 5 });
        if (!real) {
          c.setLineDash([4, 4]);
          box(c, x - w / 2, y - 14, w, 28, { stroke: color, width: 1.5, radius: 5 });
          c.setLineDash([]);
        }
        write(c, text, x, y + 0.5, { size: w > 60 ? 12 : 11, mono: true, color: strong ? colors.stage : colors.ink });
      }
      if (isRoot) write(c, "Root", at(level, 0)[0] + w / 2 + 8, at(level, 0)[1], { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    });
    const leaves = rows[0].length;
    for (let i = 0; i < leaves + (leaves % 2); i++) {
      const [x, y] = at(0, i);
      write(c, i < count.value ? NAMES[i] : NAMES[count.value - 1], x, y + 28, { size: 13, color: i === index() ? colors.ink : colors.muted });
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
