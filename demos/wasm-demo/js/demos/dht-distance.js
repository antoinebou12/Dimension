// The distance of two ids: exclusive or, and what it has to do with the tree of all ids.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, h, stage } from "../ui.js";
import { box, disc, place, write } from "../networks.js";
import { IdTree, binary } from "../id-tree.js";

const BITS = 4;
const ALL = Array.from({ length: 2 ** BITS }, (_, id) => id);

export function mount(root, { idDistance, idBucket }) {
  const canvas = stage(root, "A tree with all 16 ids of 4 bits as leaves. Below each leaf is its distance from the chosen id, and brackets join the ids of a bucket");
  canvas.classList.add("grab");
  const say = caption(root);
  const sums = h("div", { class: "bits" });
  root.append(sums);
  const bar = controls(root);
  const me = bar.slider("You", { min: 0, max: 15, value: 11, format: (v) => `${v} = ${binary(v, BITS)}` }, () => show());
  const other = bar.slider("Another id", { min: 0, max: 15, value: 6, format: (v) => `${v} = ${binary(v, BITS)}` }, () => show());

  const view = new View(canvas, { flat: true });
  const tree = new IdTree(ALL, BITS);
  let held = null;
  let dirty = true;

  const bucketColor = (bucket) => mix(colors.s3, colors.shape, bucket / (BITS - 0.6));

  function show() {
    dirty = true;
    const [a, b] = [me.value, other.value];
    const d = idDistance(a, b);
    const row = (name, id, color) => h("div", {}, h("span", {}, name),
      h("span", { class: "bit-row" }, ...[...binary(id, BITS)].map((bit) => h("b", { style: `background: var(--${typeof color === "string" ? color : color(bit)})` }, bit))),
      h("span", {}, name === "XOR" ? `= ${[...binary(id, BITS)].map((bit, i) => (bit === "1" ? 2 ** (BITS - 1 - i) : null)).filter(Boolean).join(" + ") || "0"}${d && (d & (d - 1)) ? ` = ${d}` : ""}` : `= ${id}`));
    sums.replaceChildren(row("You", a, "s1"), row("Other", b, "s2"), row("XOR", d, (bit) => (bit === "1" ? "s3" : "muted")));
    say(explain(a, b, d));
  }

  function explain(a, b, d) {
    if (a === b) return "This is the same id, so all bits are equal and the distance is 0. Click another leaf.";
    const bucket = idBucket(a, b);
    const same = BITS - 1 - bucket;
    const start = same ? `Both ids start with ${binary(a, BITS).slice(0, same)}, and then they differ.` : "Already the first bit is different, so the two are in different halves of the tree.";
    const range = bucket ? `from ${2 ** bucket} to ${2 ** (bucket + 1) - 1}` : "of 1";
    return `${start} The distance is ${d}. All ids that split off at the same place have a distance ${range}.`;
  }

  function layout() {
    const { width } = view;
    const wide = width >= 640;
    return { wide, area: [wide ? 60 : 4, 34, width - (wide ? 120 : 8), wide ? 150 : 130], bits: wide ? 24 : 18, line: 12, numbers: wide ? 252 : 256 };
  }

  function fit() {
    canvas.style.height = canvas.clientWidth >= 640 ? "308px" : "300px";
  }
  fit();

  function pick(event) {
    tree.place(layout().area);
    const [x] = place(event, canvas);
    return Math.max(0, Math.min(15, Math.round((x - tree.area.left) / tree.step - 0.5)));
  }
  canvas.addEventListener("pointerdown", (event) => {
    const id = pick(event);
    held = id === me.value ? me : other;
    held.value = id;
    canvas.setPointerCapture(event.pointerId);
    show();
  });
  canvas.addEventListener("pointermove", (event) => {
    if (!held) return;
    held.value = pick(event);
    show();
  });
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (held = null));

  function draw() {
    const c = view.context;
    const { area, wide, bits, line, numbers } = layout();
    const [a, b] = [me.value, other.value];
    view.clear();
    tree.place(area);
    const bucket = idBucket(a, b);
    if (bucket >= 0) tree.shade(c, tree.range(b, BITS - bucket), fade(colors.s2, 0.15), wide ? 98 : 104);
    tree.drawLines(c);
    const bottom = tree.y(null);
    for (const id of ALL) {
      const own = id === a;
      tree.drawLeaf(c, id, { fill: own ? colors.s1 : bucketColor(idBucket(a, id)), ring: id === b ? colors.s2 : colors.stage, width: id === b ? 3 : 1.5 });
      const x = tree.x(id);
      if (wide) write(c, binary(id, BITS), x, bottom + bits, { size: 14, mono: true, weight: own || id === b ? 700 : 400, color: own ? colors.s1 : id === b ? colors.s2 : colors.ink });
      else tree.drawBits(c, id, 0, bottom + bits, line, own || id === b);
      write(c, String(idDistance(a, id)), x, numbers - 14, { size: wide ? 16 : 12.5, color: own ? colors.s1 : id === b ? colors.s2 : colors.ink });
    }
    if (wide) write(c, "distance", 8, numbers - 14, { size: 11.5, align: "left", weight: 400, color: colors["ink-2"] });
    // One bracket for each bucket.
    for (let i = 0; i < BITS; i++) {
      const [low, high] = tree.range(a ^ (1 << i), BITS - i);
      const [left, right] = [tree.x(low - 0.5) + 3, tree.x(high - 0.5) - 3];
      box(c, left, numbers + 2, right - left, 6, { fill: bucketColor(i), radius: 3 });
      const text = i ? `${2 ** i}–${2 ** (i + 1) - 1}` : "1";
      const chosen = i === bucket;
      write(c, wide && i > 1 ? `distance ${text}` : text, (left + right) / 2, numbers + 22, { size: wide ? 13 : 11.5, weight: chosen ? 700 : 400, color: chosen ? colors.s2 : colors["ink-2"] });
      if (wide && i > 1) write(c, i === BITS - 1 ? "the other half" : "the other half of your half", (left + right) / 2, numbers + 40, { size: 12, weight: 400, color: colors["ink-2"] });
    }
    disc(c, tree.x(a), numbers + 5, 4, colors.s1);
    write(c, "you", tree.x(a), numbers + 22, { size: wide ? 13 : 11.5, color: colors.s1 });
    write(c, wide ? "First bit 0: left, first bit 1: right, and so on" : "Bit 0: left, bit 1: right", 12, 15, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
  }

  show();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
