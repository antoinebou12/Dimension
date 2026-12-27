// One child under the magnifying glass: its parents, which item comes from whom, and the flips.

import { colors, fade, mix } from "../view.js";
import { box, letters, setHeight, sheet, stroke } from "../flat.js";
import { caption, choice, controls, legend, player, readouts } from "../ui.js";
import { MIXING, backpackItems } from "../backpack.js";

const ITEMS = 16;
const MEMBERS = 30;
/** Each child is told in this many steps. */
const STEPS = 3;

export function mount(root, wasm) {
  const { GeneticBackpack } = wasm;
  const mixing = choice(root, "How to mix two parents", MIXING, "one", () => another());
  const view = sheet(root, "Two parents and their child, item by item");
  legend(root, [["s1", "From the first parent"], ["s2", "From the second parent"], ["s3", "Flipped by chance"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 1.6, onChange: () => (view.dirty = true) });
  const row = controls(root);
  row.button("Another child", () => another());
  const mutation = row.slider("Chance to flip an item", { min: 0, max: 0.3, step: 0.01, value: 0.06, format: (v) => `${Math.round(100 * v)}%` }, () => another());
  const out = readouts(root, { first: "First parent", second: "Second parent", child: "Child" });

  const goods = backpackItems(wasm, ITEMS, 5);
  let seed = 0;
  let family;

  /** Looks for a child with something to see: its parents differ, and an item is flipped. */
  function another() {
    for (let tries = 0; tries < 50; tries++) {
      seed += 1;
      const bag = new GeneticBackpack(goods.flat, goods.limit, MEMBERS, seed);
      for (let i = 0; i < 2; i++) bag.next(mixing.value, 0.9, 0.03, 3, 0);
      const before = bag.genes();
      bag.next(mixing.value, 1, mutation.value, 3, 0);
      const child = seed % MEMBERS;
      const of = (genes, member) => Array.from(genes.subarray(member * ITEMS, (member + 1) * ITEMS));
      const parents = Array.from(bag.parents(child), (member) => of(before, member));
      family = { parents, child: of(bag.genes(), child), origin: Array.from(bag.origin(child)) };
      bag.free();
      const different = parents[0].filter((bit, i) => bit !== parents[1][i]).length;
      const firsts = family.origin.filter((o) => o & 1).length;
      const flips = family.origin.filter((o) => o >= 2).length;
      if (different >= 5 && firsts > 2 && firsts < ITEMS - 2 && (flips || !mutation.value)) break;
    }
    steps.restart();
    steps.setMax(STEPS);
  }

  const sum = (bits, key) => bits.reduce((total, bit, i) => total + bit * goods.items[i][key], 0);
  function worth(bits) {
    const [weight, value] = [sum(bits, "weight"), sum(bits, "value")];
    return weight > goods.limit ? `${weight - goods.limit} too heavy` : `value ${value}`;
  }

  function draw() {
    const { step } = steps;
    view.clear();
    setHeight(view, 330);
    const { context: c, width } = view;
    const left = width < 500 ? 64 : 92;
    const wide = Math.min(48, (width - left - 6) / ITEMS);
    const size = Math.min(wide - (wide > 20 ? 3 : 1), 34);
    const x = (item) => left + (item + 0.5) * wide;
    const rows = [92, 152, 268];
    const { parents, child, origin } = family;

    letters(c, "Weight", left - 8, 24, { align: "right", size: 12, weight: 400, color: colors.muted });
    letters(c, "Value", left - 8, 46, { align: "right", size: 12, weight: 400, color: colors.muted });
    goods.items.forEach(({ weight, value }, item) => {
      const small = { size: Math.min(12, 0.55 * wide), weight: 400, color: colors.muted };
      letters(c, weight, x(item), 24, small);
      letters(c, value, x(item), 46, small);
    });

    const cell = (item, y, bit, color, { faint = false, ring } = {}) => {
      const strength = faint ? 0.3 : 1;
      box(c, x(item) - size / 2, y - size / 2, size, size, {
        fill: bit ? mix(colors.stage, color, strength) : colors.stage,
        stroke: ring ?? mix(colors.stage, color, 0.55 * strength),
        line: ring ? 4 : 1.5,
      });
      letters(c, bit, x(item), y, { size: Math.min(14, 0.6 * size), color: bit ? colors.stage : fade(colors.muted, strength) });
    };
    parents.forEach((bits, parent) => {
      const color = colors[parent ? "s2" : "s1"];
      letters(c, parent ? "Parent 2" : "Parent 1", left - 8, rows[parent], { align: "right", color });
      bits.forEach((bit, item) => {
        const taken = (origin[item] & 1) === (parent ? 0 : 1);
        cell(item, rows[parent], bit, color, { faint: step > 0 && !taken });
        if (step > 0 && taken) stroke(c, [[x(item), rows[parent] + size / 2 + 3], [x(item), rows[2] - size / 2 - 6]], fade(color, parent ? 0.8 : 0.45), 1.5, { arrow: true });
      });
    });
    if (step > 0) {
      letters(c, "Child", left - 8, rows[2], { align: "right" });
      child.forEach((bit, item) => {
        const flipped = origin[item] >= 2;
        const color = colors[origin[item] & 1 ? "s1" : "s2"];
        const now = step === 1 && flipped ? 1 - bit : bit;
        cell(item, rows[2], now, color, { ring: step > 1 && flipped ? colors.s3 : undefined });
      });
    }
    out.set({ first: worth(parents[0]), second: worth(parents[1]), child: step === STEPS ? worth(child) : "–" });
    say(sentence());
  }

  function sentence() {
    const flips = family.origin.filter((o) => o >= 2).length;
    const { step } = steps;
    if (step === 0) return "Two parents. Each won a contest against two rivals that were drawn by chance. 1 means that the item is packed.";
    if (step === 1) {
      return {
        one: "One cut at a random place. The child takes the items before it from one parent and the rest from the other.",
        two: "Two cuts at random places. The child takes the piece between them from one parent and the rest from the other.",
        coins: "A coin for each item decides which parent it comes from.",
      }[mixing.value];
    }
    if (step === 2) return flips ? `Then ${flips === 1 ? "one item is" : `${flips} items are`} flipped by chance. This can bring back what both parents have lost.` : "Each item could be flipped by chance, but this time none was.";
    const score = (bits) => {
      const over = sum(bits, "weight") - goods.limit;
      return over > 0 ? -over : sum(bits, "value");
    };
    const best = Math.max(...family.parents.map(score));
    if (score(family.child) > best) return "This child is better than both parents, so it will probably have children of its own.";
    if (score(family.child) === best) return "This child is as good as its better parent.";
    return "This child is not better than its better parent. That is common, and the next contest will sort it out.";
  }

  another();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
