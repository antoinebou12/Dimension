// A million keys in pages of 4096 bytes: how many pages a search reads, and the bytes of a page.

import { colors, fade, mix, rgb } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, h, legend, readouts } from "../ui.js";
import { count } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { Queue, box, letters, pointer, sheet } from "../flat.js";

const MOST = 2 ** 20;
const CHUNK = 1024;
const SEARCHES = 200;
const PAGE = 4096;
const ROWS = 16;
/** The first byte after the keys of a full page. */
const VALUES = 8 + 4 * ((PAGE - 8) / 8);

export function mount(root, { IndexRace }) {
  const numbers = readouts(root, { keys: "Keys", pages: "Pages read, B+ tree", binary: "Pages read, binary tree", nodes: "Numbers compared, binary tree" });
  const chart = lineChart(root, { title: "Pages that a search reads", x: "Number of keys, as a power of 2", y: "pages", height: 230 });
  root.append(h("h3", {}, "The bytes of one page"));
  const level = choice(root, "Which page", [["0", "Root"], ["1", "Middle"], ["2", "Leaf"]], "2", () => load());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const map = sheet(pair, "All 4096 bytes of a page as colored squares, 64 in a row");
  const view = sheet(pair, "Some bytes of the page as numbers with base 16");
  legend(root, [["s2", "Header"], ["s1", "Keys"], ["s3", "Values, or pages below"], ["muted", "Free or old bytes"]]);
  const say = caption(root);
  const from = controls(root).slider("First row of the numbers", { min: 0, max: PAGE / 16 - ROWS, value: 0, format: (v) => `byte ${16 * v}` }, () => (dirty = true));
  const race = new IndexRace(1);
  const lines = { tree: [], pages: [], nodes: [] };
  const picture = new Pixels(64, 64);
  const queue = new Queue(5);
  let bytes = new Uint8Array(PAGE);
  let dirty = true;

  function measure() {
    const power = Math.round(Math.log2(race.size)); // A few random keys come twice, and count once.
    const [tree, nodes, pages] = race.search(SEARCHES);
    lines.tree.push([power, tree]);
    lines.pages.push([power, pages]);
    lines.nodes.push([power, nodes]);
    chart.update({ series: [
      { name: "B+ tree", color: "s1", points: lines.tree },
      { name: "Binary tree", color: "s2", points: lines.pages },
      { name: "Numbers compared in the binary tree", quiet: true, points: lines.nodes },
    ] });
    numbers.set({ keys: count(race.size), pages: tree.toFixed(1), binary: pages.toFixed(1), nodes: nodes.toFixed(1) });
  }

  /** Bytes 2 and 3 of the header are the number of keys. */
  const keys = () => bytes[2] + 256 * bytes[3];
  const word = (at) => bytes[at] + 256 * (bytes[at + 1] + 256 * (bytes[at + 2] + 256 * bytes[at + 3]));

  function kind(at) {
    if (at < 8) return "s2";
    if (at < VALUES) return at < 8 + 4 * keys() ? "s1" : "muted";
    return at < VALUES + 4 * keys() ? "s3" : "muted";
  }

  function load() {
    bytes = race.page(Math.min(Number(level.value), race.height - 1));
    const leaf = bytes[0] === 0;
    const hex = (at, size) => [...bytes.subarray(at, at + size)].map((b) => b.toString(16).padStart(2, "0")).join(" ");
    say(`Byte 0 is ${bytes[0]}, so this is ${leaf ? "a leaf" : "a page with signposts"}. Bytes 2 and 3 are ${hex(2, 2)}: it has ${keys()} keys. Bytes 4 to 7 are the ${leaf ? "next leaf" : "first page below"}: page ${word(4)}. The first key starts at byte 8: ${hex(8, 4)} is ${count(word(8))}, with the lowest byte first.`);
    dirty = true;
  }

  function draw() {
    const row = from.value;
    picture.paint((at) => {
      const name = kind(at);
      const strength = name === "muted" ? 0.1 + 0.1 * (bytes[at] / 255) : 0.35 + 0.65 * (bytes[at] / 255);
      return rgb(mix(colors.stage, colors[name], strength));
    });
    map.clear();
    const { x, y, scale } = picture.fit(map, { margin: 8 });
    map.context.lineWidth = 2;
    map.context.strokeStyle = colors.ink;
    map.context.strokeRect(x - 1, y + (row / 4) * scale - 1, 64 * scale + 2, (ROWS / 4) * scale + 2);
    map.area = { x, y, scale };

    const c = view.context;
    const left = Math.min(44, 0.13 * view.width);
    const wide = Math.min(26, (view.width - left - 6) / 16);
    const high = (view.height - 12) / ROWS;
    view.clear();
    for (let line = 0; line < ROWS; line++) {
      const middle = 6 + (line + 0.5) * high;
      letters(c, String(16 * (row + line)), left - 6, middle, { size: 11, align: "right", color: colors.muted, weight: 400 });
      for (let i = 0; i < 16; i++) {
        const at = 16 * (row + line) + i;
        const name = kind(at);
        if (name !== "muted") box(c, left + i * wide + 0.5, middle - high / 2 + 1, wide - 1, high - 2, { fill: fade(colors[name], (at >> 2) % 2 ? 0.2 : 0.36), radius: 2 });
        letters(c, bytes[at].toString(16).padStart(2, "0"), left + (i + 0.5) * wide, middle, { size: Math.min(13, 0.62 * wide), mono: true, weight: 500, color: name === "muted" ? colors.muted : colors.ink });
      }
    }
  }

  function pick(event) {
    if (event.type === "pointermove" && !event.buttons) return;
    const row = 4 * Math.floor((pointer(map, event)[1] - map.area.y) / map.area.scale);
    from.value = Math.max(0, Math.min(PAGE / 16 - ROWS, row - ROWS / 2));
    dirty = true;
  }
  map.canvas.addEventListener("pointerdown", pick);
  map.canvas.addEventListener("pointermove", pick);

  race.grow(CHUNK);
  measure();
  load();
  queue.start(MOST / CHUNK - 1, (i) => {
    race.grow(CHUNK);
    if (Math.log2(i + 2) % 1 === 0) measure();
    // The first key has new neighbors all the time, so the picture shows how a leaf fills and splits.
    if (i % 16 === 0 || i === MOST / CHUNK - 2) load();
  });
  return {
    redraw: () => (dirty = true),
    frame() {
      queue.run();
      if (!dirty && !map.dirty && !view.dirty) return;
      draw();
      dirty = map.dirty = view.dirty = false;
    },
  };
}
