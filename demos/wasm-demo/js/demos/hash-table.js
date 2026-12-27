// The same keys in two hash tables: one with the Robin Hood rule, one with plain linear probing.

import { colors, sequential, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, h, legend, player, readouts } from "../ui.js";
import { box, field, groups, head, letters, pointer, sheet, stroke } from "../flat.js";

const SLOTS = 32;
const MOST = 28;
const LIST = [48, 67, 65, 92, 57, 58, 46, 41, 79, 37, 34, 70, 17, 89, 98, 39, 28, 91, 94, 45, 26, 52, 15, 83, 69, 30, 32, 54];
const [NEXT, SWAP] = [0, 1];

export function mount(root, { SlotTable, probeLengths }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = [["robin", "Robin Hood rule", true], ["linear", "Who comes first stays", false]].map(([id, name, robin]) => {
    const cell = h("div", {}, h("h3", {}, name));
    pair.append(cell);
    return { id, robin, view: sheet(cell, `The ${SLOTS} slots of a hash table: ${name}`, "low") };
  });
  legend(root, [["s2", "Looks for a slot"], ["s1", "In a slot, stronger color if it is far from home"], ["s3", "Looked at by the search"]]);
  const steps = player(root, { label: "Step", interval: 0.3, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, {
    load: "Full", average: "Average distance, both", robin: "Farthest, Robin Hood", linear: "Farthest, other table",
  });
  const bar = controls(root);
  const input = field(bar, "Number", { value: "75", size: 4, max: 3, number: true, onEnter: () => insert() });
  bar.button("Insert", () => insert());
  bar.button("Remove", () => remove());
  bar.button("Find", () => find());
  const load = bar.slider("Fill the tables with", { min: 4, max: MOST, value: 22, format: (n) => `${n} keys` }, () => fill(false));
  const chart = lineChart(root, { title: "Search for a key that is not there", x: "How full the table is, in percent", y: "slots looked at", height: 220 });
  const lines = [{ name: "Robin Hood", color: "s1", points: [] }, { name: "Other table", color: "s2", points: [] }];
  for (let percent = 10; percent <= 85; percent += 5)
    lines.forEach((line, i) => line.points.push([percent, probeLengths(i === 0, percent)[2]]));
  chart.update({ series: lines });

  /** Each picture has the slots of both tables, and which key looks for a place at which slot. */
  let film = [];
  let looked = null;
  let dirty = true;

  const homeOf = (key) => lanes[0].table.visited(key)[0];
  const away = (key, slot) => (slot - homeOf(key) + SLOTS) % SLOTS;
  const read = (table) => groups(table.slots(), 2).map(([key, distance]) => (key ? { key: key - 1, away: distance } : null));
  const has = (key) => film.at(-1).robin.slots.some((slot) => slot?.key === key);

  function add(key) {
    const runs = lanes.map(({ id, table }) => {
      let slots = film.at(-1)[id].slots;
      return groups(table.insert(key), 3).map(([slot, hand, step]) => {
        const there = slots[slot];
        const picture = { slots, hand, slot, there, step };
        if (step !== NEXT) {
          slots = [...slots];
          slots[slot] = { key: hand, away: away(hand, slot) };
        }
        return picture;
      });
    });
    const after = lanes.map(({ table }) => ({ slots: read(table) }));
    const count = Math.max(...runs.map((run) => run.length));
    for (let i = 0; i < count; i++) {
      const [robin, linear] = runs.map((run, k) => run[i] ?? after[k]);
      film.push({ robin, linear, text: describe(runs[0], i, key) });
    }
    film.push({ robin: after[0], linear: after[1], text: `${key} is in both tables.` });
  }

  function describe(run, i, key) {
    const picture = run[i];
    if (!picture) return `Robin Hood is done. In the other table, ${key} still looks for a free slot.`;
    const { hand, slot, there, step } = picture;
    const far = away(hand, slot);
    const start = i ? `${hand} is now ${far} from home.` : `The hash of ${hand} says slot ${slot}. This is its home.`;
    if (!there) return `${start} Slot ${slot} is free, so it stays here.`;
    const other = `${there.key} is here, and it is ${there.away ? `${there.away} from` : "at"} home`;
    return step === SWAP ? `${start} ${other}. Robin Hood: ${hand} takes the slot, and ${there.key} has to move on.` : `${start} ${other}, so ${hand} goes on.`;
  }

  function fill(play = true) {
    for (const lane of lanes) {
      lane.table?.free();
      lane.table = new SlotTable(SLOTS, lane.robin);
    }
    const [robin, linear] = lanes.map(({ table }) => ({ slots: read(table) }));
    film = [{ robin, linear, text: "Two empty tables." }];
    for (const key of LIST.slice(0, load.value)) add(key);
    if (play) steps.restart();
    steps.setMax(film.length - 1, film.length - 1);
  }

  function number() {
    const key = Number.parseInt(input.value, 10);
    if (Number.isInteger(key) && key >= 0 && key <= 999) return key;
    say("Type a whole number from 0 to 999.");
    return null;
  }

  function insert() {
    const key = number();
    if (key === null) return;
    if (has(key)) return say(`${key} is already there.`);
    if (lanes[0].table.size >= MOST) return say("The tables are ⅞ full. Now a real table would double the number of its slots.");
    const last = film.length;
    add(key);
    steps.setMax(film.length - 1, last);
    steps.play();
  }

  function remove() {
    const key = number();
    if (key === null) return;
    if (!has(key)) return say(`${key} is not in the tables.`);
    const before = film.at(-1);
    const moved = lanes.map(({ id, table }) => {
      table.remove(key);
      const slots = read(table);
      return slots.filter((slot, i) => slot && before[id].slots[i]?.key !== slot.key).length;
    });
    const [robin, linear] = lanes.map(({ table }) => ({ slots: read(table) }));
    film.push({ robin, linear, text: `${key} is gone. So that no search stops at the hole, keys after it move back: ${moved[0]} with Robin Hood, ${moved[1]} in the other table.` });
    steps.setMax(film.length - 1, film.length - 1);
  }

  function find() {
    const key = number();
    if (key === null) return;
    steps.go(film.length - 1);
    looked = Object.fromEntries(lanes.map(({ id, table }) => [id, new Set(table.visited(key))]));
    say(`${key} ${has(key) ? "is there" : "is not there"}. The search looks at ${looked.robin.size} ${looked.robin.size === 1 ? "slot" : "slots"} with Robin Hood, and at ${looked.linear.size} in the other table.`);
    dirty = true;
  }

  function show() {
    const picture = film[steps.step];
    const most = ({ slots }) => slots.reduce((far, slot) => Math.max(far, slot?.away ?? 0), 0);
    const full = picture.robin.slots.filter(Boolean);
    const sum = full.reduce((all, slot) => all + slot.away, 0);
    numbers.set({
      load: `${Math.round((100 * full.length) / SLOTS)} %`, average: (sum / Math.max(1, full.length)).toFixed(1),
      robin: most(picture.robin), linear: most(picture.linear),
    });
    say(picture.text);
    looked = null;
    dirty = true;
  }

  /** Place of a slot: two rows with 16 slots, or four rows with 8 on small screens. */
  function place(view, slot) {
    const columns = view.width < 380 ? 8 : 16;
    const rows = SLOTS / columns;
    const wide = (view.width - 8) / columns;
    const high = view.height / rows;
    const size = Math.min(wide - 3, 30, high - 34);
    return { x: 4 + (slot % columns) * wide + (wide - size) / 2, y: Math.floor(slot / columns) * high + (high - size) / 2 + 6, size };
  }

  function draw({ id, view }) {
    const c = view.context;
    const { slots, hand, slot: at, there, step } = film[steps.step][id];
    view.clear();
    slots.forEach((slot, i) => {
      const { x, y, size } = place(view, i);
      const middle = x + size / 2;
      const seen = looked?.[id].has(i);
      const far = Math.min(1, (slot?.away ?? 0) / 8);
      const fill = slot ? sequential(far) : mix(colors.stage, colors.shape, 0.15);
      box(c, x, y, size, size, { fill, stroke: seen ? colors.s3 : slot ? null : colors.line, line: seen ? 3.5 : 1 });
      if (slot) {
        letters(c, String(slot.key), middle, y + size / 2, { size: Math.min(13, 0.5 * size + 1), color: far > 0.4 ? colors.stage : colors.ink });
        letters(c, slot.away ? `+${slot.away}` : "0", middle, y + size + 9, { size: 11, weight: slot.away ? 600 : 400, color: slot.away ? colors.ink : colors.muted });
      } else {
        letters(c, String(i), middle, y + size / 2, { size: 10, weight: 400, color: colors.muted });
      }
    });
    if (hand === undefined) return;
    const { x, y, size } = place(view, at);
    const middle = x + size / 2;
    box(c, x - 2, y - size - 5, size + 4, size - 4, { fill: colors.s2 });
    letters(c, String(hand), middle, y - size / 2 - 7, { size: Math.min(13, 0.5 * size + 1), color: "#fff" });
    box(c, x - 1, y - 1, size + 2, size + 2, { stroke: colors.s2, line: 2.5 });
    if (step === SWAP || !there) head(c, [middle, y - 8], [middle, y + 3], colors.s2, 7);
    else stroke(c, [[x + size + 1, y - size / 2 - 7], [x + size + 11, y - size / 2 - 7]], colors.s2, 2, { arrow: true });
  }

  for (const { id, view } of lanes) {
    view.canvas.addEventListener("click", (event) => {
      const [x, y] = pointer(view, event);
      film[steps.step][id].slots.forEach((slot, i) => {
        const at = place(view, i);
        if (slot && x >= at.x && x <= at.x + at.size && y >= at.y && y <= at.y + at.size) input.value = slot.key;
      });
    });
  }

  fill();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      for (const lane of lanes) {
        draw(lane);
        lane.view.dirty = false;
      }
      dirty = false;
    },
  };
}
