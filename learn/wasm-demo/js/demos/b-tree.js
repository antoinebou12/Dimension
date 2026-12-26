// A B+ tree with a few keys per page: how pages split, and which pages a search reads.

import { colors, mix } from "../view.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { box, field, head, letters, pointer, sheet, stroke } from "../flat.js";

const MOST = 40;
const START = [52, 17, 83, 30, 95, 8, 64, 41, 23, 76, 12, 59, 88, 35, 70, 3, 47, 91, 27, 68];
const ROW = 21;
const TOP = 14;

/** Reads the pages of a `PagedIndex` and says for each one which pages are its children. */
function readPages(flat) {
  const pages = [];
  for (let at = 0; at < flat.length;) {
    const [number, level, keys, children] = flat.subarray(at, at + 4);
    at += 4;
    pages.push({ number, level, keys: [...flat.subarray(at, at + keys)], children: [...flat.subarray(at + keys, at + keys + children)] });
    at += keys + children;
  }
  return pages;
}

const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

export function mount(root, { PagedIndex }) {
  const view = sheet(root, "The pages of a B+ tree: signposts at the top, and all keys in the leaves at the bottom");
  legend(root, [["s1", "New key"], ["s2", "New page after a split"], ["s3", "Page that is read"]]);
  const steps = player(root, { label: "Change", interval: 0.8, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { keys: "Keys", pages: "Pages", levels: "Levels", read: "Pages read in this step" });
  const bar = controls(root);
  const input = field(bar, "Number", { value: "62", size: 4, max: 2, number: true, onEnter: () => change("insert") });
  bar.button("Insert", () => change("insert"));
  bar.button("Remove", () => change("remove"));
  bar.button("Find", () => find());
  const until = field(bar, "Up to", { value: "85", size: 4, max: 2, number: true, onEnter: () => scan() });
  bar.button("Find all in between", () => scan());
  const room = bar.slider("Keys per page", { min: 3, max: 6, value: 4 }, () => fill());
  bar.button("Start again", () => fill());

  let tree = null;
  let film = [];
  let marked = null;
  const places = new Map();
  let dirty = true;

  const leafOf = (pages, key) => pages.find((page) => !page.children.length && page.keys.includes(key));

  function apply(what, key) {
    const before = film.at(-1).pages;
    const known = Boolean(leafOf(before, key));
    const path = [...tree.path(key)];
    if (known === (what === "insert")) {
      film.push({ ...film.at(-1), path, fresh: new Set(), key: -1, text: known ? `${key} is already there.` : `${key} is not in the tree.` });
      return;
    }
    if (what === "insert") tree.insert(key, key);
    else tree.remove(key);
    const pages = readPages(tree.pages());
    const old = new Set(before.map((page) => page.number));
    const fresh = new Set(pages.filter((page) => !old.has(page.number)).map((page) => page.number));
    const [higher, lower] = [pages[0].number !== before[0].number && fresh.size > 0, pages.at(-1).level < before.at(-1).level];
    let text = "";
    if (what === "insert") {
      text = !fresh.size ? `${key} goes into a leaf with a free place.`
        : higher ? `There is no place for ${key}, so ${plural(fresh.size - 1, "page")} split. The root was full too, so a new root grows above it.`
          : `There is no place for ${key} in its leaf. The leaf splits into two halves, and the page above gets one more signpost.`;
    } else {
      const home = leafOf(before, key).number;
      const same = (page) => pages.find((p) => p.number === page.number)?.keys.join() === page.keys.join();
      const others = before.some((page) => !page.children.length && page.number !== home && !same(page));
      text = pages.length < before.length ? `${key} is gone. Its leaf was less than half full, so two leaves became one.${lower ? " The root had only one child left, so the tree is one level lower." : ""}`
        : others ? `${key} is gone. Its leaf was less than half full, so it got a key from its neighbor.` : `${key} is gone. The leaf is still at least half full.`;
    }
    film.push({ pages, path, fresh, key: what === "insert" ? key : -1, text });
  }

  function fill() {
    tree?.free();
    tree = new PagedIndex(room.value);
    places.clear();
    film = [{ pages: readPages(tree.pages()), path: [], fresh: new Set(), key: -1, text: "One empty page. It is the root and a leaf at the same time." }];
    for (const key of START) apply("insert", key);
    steps.restart();
    steps.setMax(film.length - 1);
  }

  function number(from) {
    const value = Number.parseInt(from.value, 10);
    if (Number.isInteger(value) && value >= 0 && value <= 99) return value;
    say("Type a whole number from 0 to 99.");
    return null;
  }

  function change(what) {
    const key = number(input);
    if (key === null) return;
    if (what === "insert" && tree.size >= MOST) return say(`This picture has room for ${MOST} keys. Remove one first.`);
    apply(what, key);
    steps.setMax(film.length - 1, film.length - 1);
  }

  function find() {
    const key = number(input);
    if (key === null) return;
    steps.go(film.length - 1);
    const path = [...tree.path(key)];
    mark(path, (k) => k === key);
    say(`The search reads ${plural(path.length, "page")}, one on each level. ${leafOf(film.at(-1).pages, key) ? `${key} is there.` : `${key} is not there.`}`);
  }

  function scan() {
    const [from, to] = [number(input), number(until)];
    if (from === null || to === null) return;
    if (from > to) return say("The first number must not be larger than the second one.");
    steps.go(film.length - 1);
    const leaves = [...tree.scan(from, to)];
    const path = [...new Set([...tree.path(from), ...leaves])];
    const found = film.at(-1).pages.filter((page) => !page.children.length).flatMap((page) => page.keys).filter((k) => k >= from && k <= to);
    mark(path, (k) => k >= from && k <= to);
    say(`The search goes down once to ${from}. Then it follows the links from leaf to leaf up to ${to}. It finds ${plural(found.length, "key")} and reads ${plural(path.length, "page")}.`);
  }

  function mark(path, wanted) {
    marked = { path, wanted };
    numbers.set({ read: path.length });
    dirty = true;
  }

  function show() {
    const { pages, path, text } = film[steps.step];
    marked = null;
    numbers.set({
      keys: pages.filter((page) => !page.children.length).reduce((sum, page) => sum + page.keys.length, 0),
      pages: pages.length, levels: pages.at(-1).level + 1, read: path.length,
    });
    say(text);
    dirty = true;
  }

  /** Middle of each page. The leaves share the width, and a page above is over its children. */
  function layout(pages) {
    const levels = pages.at(-1).level + 1;
    const leaves = pages.filter((page) => !page.children.length);
    const column = view.width / leaves.length;
    const down = Math.min(96, (view.height - 2 * TOP - 16 - room.value * ROW) / Math.max(1, levels - 1));
    const at = new Map(leaves.map((page, i) => [page.number, [(i + 0.5) * column, TOP + page.level * down]]));
    for (const page of pages.filter((p) => p.children.length).reverse()) {
      const xs = page.children.map((child) => at.get(child)[0]);
      at.set(page.number, [(xs[0] + xs.at(-1)) / 2, TOP + page.level * down]);
    }
    return { at, column };
  }

  function draw(dt) {
    const c = view.context;
    const { pages, path, fresh, key } = film[steps.step];
    const { at: goals, column } = layout(pages);
    const follow = 1 - Math.exp(-9 * dt);
    let moving = false;
    const at = new Map();
    for (const [page, goal] of goals) {
      const now = places.get(page) ?? goal;
      const next = now.map((v, i) => (Math.abs(goal[i] - v) < 0.4 ? goal[i] : v + (goal[i] - v) * follow));
      moving ||= next[0] !== goal[0] || next[1] !== goal[1];
      at.set(page, next);
    }
    places.clear();
    for (const [page, place] of at) places.set(page, place);

    const read = new Set(marked?.path ?? path);
    const wide = Math.min(34, column - 5);
    const signpost = Math.min(27, Math.max(17, column - 6));
    view.clear();
    for (const page of pages) {
      const [x, y] = at.get(page.number);
      const left = x - (page.keys.length * signpost) / 2;
      page.children.forEach((child, i) => {
        const used = read.has(child) && read.has(page.number);
        const [cx, cy] = at.get(child);
        stroke(c, [[left + i * signpost, y + ROW], [cx, cy]], used ? colors.s3 : colors.muted, used ? 2.5 : 1.2);
      });
    }
    let last = null;
    for (const page of pages) {
      const [x, y] = at.get(page.number);
      const leaf = !page.children.length;
      const [w, h] = leaf ? [wide, room.value * ROW] : [page.keys.length * signpost, ROW];
      const edge = fresh.has(page.number) && !marked ? colors.s2 : read.has(page.number) ? colors.s3 : colors.muted;
      box(c, x - w / 2, y, w, h, { fill: mix(colors.stage, colors.shape, leaf ? 0.18 : 0.45), stroke: edge, line: edge === colors.muted ? 1.2 : 2.5 });
      page.keys.forEach((k, i) => {
        const [kx, ky] = leaf ? [x, y + (i + 0.5) * ROW] : [x - w / 2 + (i + 0.5) * signpost, y + ROW / 2];
        const hot = leaf && (marked ? marked.wanted(k) : k === key);
        if (hot) box(c, x - w / 2 + 2, ky - ROW / 2 + 2, w - 4, ROW - 4, { fill: marked ? colors.s3 : colors.s1, radius: 3 });
        letters(c, String(k), kx, ky, { size: Math.min(13, 0.68 * Math.min(leaf ? wide : signpost, ROW)), color: hot ? "#fff" : colors.ink, weight: leaf ? 600 : 700 });
      });
      if (!leaf) continue;
      const foot = y + h + 9;
      if (last) {
        const [from, to] = [[last[0], last[1]], [x, foot]];
        const used = marked && last[2] && read.has(page.number);
        stroke(c, [from, to], used ? colors.s3 : colors.muted, used ? 2.5 : 1.2);
        if (column > 14) head(c, from, [x - 2, foot], used ? colors.s3 : colors.muted, 6);
      }
      last = [x, foot, read.has(page.number)];
    }
    return moving;
  }

  view.canvas.addEventListener("click", (event) => {
    const [x, y] = pointer(view, event);
    for (const page of film[steps.step].pages.filter((p) => !p.children.length)) {
      const [px, py] = places.get(page.number);
      const row = Math.floor((y - py) / ROW);
      if (Math.abs(x - px) < 18 && page.keys[row] !== undefined) input.value = page.keys[row];
    }
  });

  fill();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !view.dirty) return;
      dirty = draw(dt);
      view.dirty = false;
    },
  };
}
