// The same numbers in a tree that rotates and in one that does not.

import { colors, mix } from "../view.js";
import { caption, controls, h, legend, player, readouts } from "../ui.js";
import { box, field, letters, pointer, sheet, stroke } from "../flat.js";

const MOST = 31;
const TOP = 26;

/** Reads the pictures of a `KeyTree`: which key turns, and the nodes from left to right. */
function pictures(flat) {
  const out = [];
  for (let at = 0; at < flat.length;) {
    const [turning, count] = [flat[at], flat[at + 1]];
    at += 2;
    const nodes = [];
    for (let i = 0; i < count; i++, at += 4) {
      const [key, level, parent, height] = flat.subarray(at, at + 4);
      nodes.push({ key, level, parent: parent - 1, height, place: i });
    }
    nodes.forEach((node) => (node.sides = [0, 0]));
    for (const node of nodes) if (node.parent >= 0) nodes[node.parent].sides[node.place < node.parent ? 0 : 1] = node.height;
    out.push({ turning: turning - 1, nodes });
  }
  return out;
}

export function mount(root, { KeyTree }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const lanes = [["avl", "With rotations (AVL tree)", true], ["plain", "Without rotations", false]].map(([id, name, balanced]) => {
    const cell = h("div", {}, h("h3", {}, name));
    pair.append(cell);
    return { id, balanced, view: sheet(cell, `A search tree: ${name}`), places: new Map() };
  });
  legend(root, [["s1", "New"], ["s2", "Out of balance, goes down next"], ["s3", "Looked at by the search"]]);
  const steps = player(root, { label: "Picture", interval: 0.9, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { keys: "Numbers", least: "Best possible height", avl: "Height with rotations", plain: "Height without" });
  const bar = controls(root);
  const input = field(bar, "Number", { value: "55", size: 5, max: 4, number: true, onEnter: () => change("insert") });
  bar.button("Insert", () => change("insert"));
  bar.button("Remove", () => change("remove"));
  bar.button("Find", () => find());
  bar.button("10 sorted numbers", () => fill(Array.from({ length: 10 }, (_, i) => 10 * i + 10)));
  bar.button("15 random numbers", () => fill([52, 17, 83, 30, 95, 8, 64, 41, 23, 76, 12, 59, 88, 35, 70]));

  /** All pictures since the last start. Each one has a picture of both trees. */
  let film = [];
  let trees = [];
  let looked = null;
  let dirty = true;
  const empty = { turning: -1, nodes: [] };

  function note(text) {
    const now = film.at(-1);
    film.push({ avl: now?.avl ?? empty, plain: now?.plain ?? empty, text });
  }

  function apply(what, key) {
    const [avl, plain] = trees.map((tree) => pictures(tree[what](key)));
    const before = film.at(-1)?.avl.nodes.some((node) => node.key === key) ?? false;
    if (before === (what === "insert")) return note(before ? `${key} is already there.` : `${key} is not in the tree.`);
    const fresh = what === "insert" ? key : -1;
    avl.forEach((picture, i) => {
      const { turning, nodes } = picture;
      const node = nodes.find((n) => n.key === turning);
      const [left, right] = node?.sides ?? [];
      const start = i ? "" : what === "insert" ? `${key} becomes a new leaf. ` : `${key} is gone. `;
      const text = !node ? (i ? "Balanced again." : `${start}The tree is still balanced.`)
        : Math.abs(left - right) > 1 ? `${start}At ${turning}, there ${left === 1 ? "is 1 level" : `are ${left} levels`} on the left and ${right} on the right. So ${turning} goes down to the ${left > right ? "right" : "left"}.`
          : `${start}The high part is in the middle, so ${turning} turns first.`;
      film.push({ avl: { ...picture, fresh }, plain: { ...plain.at(-1), fresh }, text });
    });
  }

  function fill(keys) {
    trees.forEach((tree) => tree.free());
    trees = lanes.map(({ balanced }) => new KeyTree(balanced));
    film = [];
    looked = null;
    lanes.forEach(({ places }) => places.clear());
    note("Two empty trees.");
    for (const key of keys) apply("insert", key);
    steps.restart();
    steps.setMax(film.length - 1);
  }

  function key() {
    const number = Number.parseInt(input.value, 10);
    if (Number.isInteger(number) && number >= 0 && number <= 999) return number;
    say("Type a whole number from 0 to 999.");
    return null;
  }

  function change(what) {
    const number = key();
    if (number === null) return;
    if (what === "insert" && trees[0].size >= MOST) return say(`This picture has room for ${MOST} numbers. Remove one first.`);
    const last = film.length - 1;
    apply(what, number);
    steps.setMax(film.length - 1, last + 1);
    if (film.length > last + 2) steps.play();
  }

  function find() {
    const number = key();
    if (number === null) return;
    steps.go(film.length - 1);
    looked = trees.map((tree) => new Set(tree.visited(number)));
    const found = film.at(-1).avl.nodes.some((node) => node.key === number);
    say(`The search for ${number} looks at ${looked[0].size} numbers with rotations and at ${looked[1].size} without. ${found ? "It finds it." : "It is not there."}`);
    dirty = true;
  }

  function show() {
    const { avl, plain, text } = film[steps.step];
    const high = ({ nodes }) => nodes.reduce((most, node) => Math.max(most, node.level + 1), 0);
    numbers.set({ keys: avl.nodes.length, least: Math.ceil(Math.log2(avl.nodes.length + 1)), avl: high(avl), plain: high(plain) });
    say(text);
    looked = null;
    dirty = true;
  }

  /** Moves the nodes toward their places. Returns whether some of them are still on the way. */
  function draw({ id, view, places }, seen, dt) {
    const c = view.context;
    const { nodes, turning, fresh } = film[steps.step][id];
    view.clear();
    if (!nodes.length) {
      places.clear();
      letters(c, "empty", view.width / 2, view.height / 2, { color: colors.muted });
      return false;
    }
    const levels = Math.max(4, ...nodes.map((node) => node.level + 1));
    const down = Math.min(58, (view.height - 2 * TOP) / (levels - 1));
    const wide = view.width / nodes.length;
    const radius = Math.min(17, Math.max(5, Math.min(0.46 * down + 2, 0.75 * wide)));
    let moving = false;
    const follow = 1 - Math.exp(-9 * dt);
    const at = nodes.map((node) => {
      const goal = [(node.place + 0.5) * wide, TOP + node.level * down];
      const now = places.get(node.key) ?? goal;
      const next = now.map((v, i) => (Math.abs(goal[i] - v) < 0.4 ? goal[i] : v + (goal[i] - v) * follow));
      moving ||= next[0] !== goal[0] || next[1] !== goal[1];
      places.set(node.key, next);
      return next;
    });
    for (const k of places.keys()) if (!nodes.some((node) => node.key === k)) places.delete(k);
    nodes.forEach((node, i) => node.parent >= 0 && stroke(c, [at[node.parent], at[i]], colors.muted, 1.5));
    nodes.forEach((node, i) => {
      const [x, y] = at[i];
      let fill = mix(colors.stage, colors.shape, 0.35);
      if (node.key === fresh) fill = colors.s1;
      if (node.key === turning) fill = colors.s2;
      if (seen?.has(node.key)) fill = colors.s3;
      const plain = fill.startsWith("#") && ![colors.s1, colors.s2, colors.s3].includes(fill);
      box(c, x - radius, y - radius, 2 * radius, 2 * radius, { fill, stroke: plain ? colors.muted : fill, radius });
      if (radius > 8) letters(c, String(node.key), x, y, { color: plain ? colors.ink : "#fff", size: Math.min(13, 0.85 * radius) });
    });
    return moving;
  }

  for (const { id, view } of lanes) {
    view.canvas.addEventListener("click", (event) => {
      const [x, y] = pointer(view, event);
      const near = film[steps.step][id].nodes.find(({ key }) => {
        const place = lanes.find((lane) => lane.id === id).places.get(key);
        return place && Math.hypot(place[0] - x, place[1] - y) < 18;
      });
      if (near) input.value = near.key;
    });
  }

  fill(Array.from({ length: 10 }, (_, i) => 10 * i + 10));
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !lanes.some(({ view }) => view.dirty)) return;
      dirty = lanes.map((lane, i) => draw(lane, looked?.[i], dt)).some(Boolean);
      lanes.forEach(({ view }) => (view.dirty = false));
    },
  };
}
