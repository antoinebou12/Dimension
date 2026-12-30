// Names and values that are spread over many peers, and what happens to them when peers leave.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";
import { box, field, place, segment, write } from "../networks.js";
import { IdTree, binary, bitText, drawArc } from "../id-tree.js";

const BITS = 8;
const NAMES = ["song.mp3", "holiday.jpg", "map.pdf", "game.zip", "letter.txt", "film.mkv"];
/** Seconds until the curves of a search are drawn. */
const MOVE = 1.2;

export function mount(root, { DhtNetwork, idOfName }) {
  const canvas = stage(root, "The tree of all peers with the names that each one keeps below it. Lines lead from the chosen key to the peers that keep it");
  canvas.style.cursor = "pointer";
  const say = caption(root);
  const body = h("tbody");
  root.append(h("div", { class: "wide-scroll" }, h("table", { class: "rows" },
    h("thead", {}, h("tr", {}, h("th", {}, "Name"), h("th", {}, "Key"), h("th", {}, "Copies"), h("th", {}, "Search"))), body)));
  const numbers = readouts(root, { here: "Peers here", found: "Names that can be found", copies: "Copies of the chosen name" });
  const bar = controls(root);
  const size = bar.slider("Copies of each name", { min: 1, max: 6, value: 3 }, () => begin());
  bar.button("A third of the peers leave", () => leave(1 / 3));
  bar.button("Copy again", () => {
    network.copyAgain();
    search = null;
    note = "Every peer has stored its names again. Now the closest peers that are still here have a copy, and each name that was left has enough of them.";
    show();
  });
  bar.button("Start again", () => begin());
  const more = controls(root);
  const name = field(more, "Another name", "notes.md", () => {}, { max: 24 });
  more.button("Store it", () => store(name.value.trim()));

  const view = new View(canvas, { flat: true });
  let network = null;
  let tree = null;
  let gone = new Set();
  let files = [];
  let chosen = 0;
  /** The last search: who asked whom, and who had the value. */
  let search = null;
  let note = "";
  let time = 0;
  let dirty = true;

  const here = () => tree.ids.filter((id) => !gone.has(id));

  function begin() {
    network?.free();
    network = new DhtNetwork(BITS, size.value, 1, 28, 6);
    tree = new IdTree(Array.from(network.ids()), BITS);
    gone = new Set();
    files = [];
    for (const text of NAMES) put(text);
    chosen = 0;
    look(0, false);
  }

  function put(text) {
    const key = idOfName(text, BITS);
    network.store(here()[0], key, text).free();
    if (!files.some((file) => file.name === text)) files.push({ name: text, key });
  }

  function store(text) {
    if (!text || !here().length) return;
    put(text);
    if (files.length > 9) files.shift();
    chosen = files.findIndex((file) => file.name === text);
    search = null;
    const file = files[chosen];
    note = `The hash of “${text}” starts with the bits ${binary(file.key, BITS)}, and this is its key. The ${size.value === 1 ? "peer" : `${size.value} peers`} closest to this key ${size.value === 1 ? "keeps" : "keep"} it now.`;
    show();
  }

  function leave(share) {
    const left = here();
    const count = Math.round(share * left.length);
    for (let i = 0; i < count; i++) {
      const id = left.splice(Math.floor(Math.random() * left.length), 1)[0];
      gone.add(id);
      network.leave(id);
    }
    search = null;
    const lost = files.filter((file) => !network.holders(file.key).length).length;
    note = `${count} peers have left without a word, and their copies are gone. ${lost ? `${lost} of ${files.length} names had all copies on them and ${lost === 1 ? "is" : "are"} lost.` : "Each name still has at least one copy."} Search for a name, or copy again before more peers leave.`;
    show();
  }

  /** Searches for a name from the peer that is farthest away on the picture. */
  function look(index, explain = true) {
    chosen = index;
    const { key, name: text } = files[index];
    const others = here().filter((id) => !network.holders(key).includes(id));
    const from = others.reduce((best, id) => (Math.abs(id - key) > Math.abs(best - key) ? id : best), others[0]);
    if (from === undefined) {
      search = null;
      note = "Every peer that is left keeps this name itself.";
      return show();
    }
    const result = network.find(from, key);
    const rounds = Array.from({ length: result.rounds }, (_, i) => Array.from(result.asked(i), (id) => ({ id, answered: result.named(i, id) !== undefined })));
    search = { from, rounds, value: result.value };
    result.free();
    const silent = rounds.flat().filter((question) => !question.answered).length;
    const asked = rounds.flat().length;
    if (!explain) note = `The name “${text}” has the key ${binary(key, BITS)}, and the peers closest to it keep a copy. Any peer can find it: it only has to compute the same key and search for it.`;
    else if (search.value) note = `Peer ${binary(from, BITS)} asked ${asked === 1 ? "one peer" : `${asked} peers, one after the other,`} and found “${text}”.${silent ? ` ${silent === 1 ? "One of them has" : `${silent} of them have`} left and did not answer, so it asked somebody else.` : ""}`;
    else note = `Peer ${binary(from, BITS)} asked ${asked} peers, but nobody has “${text}” any more. All peers with a copy have left before somebody copied it again.`;
    show();
  }

  function show() {
    dirty = true;
    time = 0;
    const holders = files.map((file) => Array.from(network.holders(file.key)));
    body.replaceChildren(...files.map((file, i) => h("tr", { "aria-current": i === chosen ? "true" : null },
      h("td", {}, file.name), h("td", {}, bitText(file.key, BITS, 0)), h("td", {}, String(holders[i].length)),
      h("td", {}, h("button", { type: "button", "aria-label": `Find ${file.name}`, onclick: () => look(i) }, "Find")))));
    numbers.set({ here: `${here().length} of ${tree.ids.length}`, found: `${holders.filter((list) => list.length).length} of ${files.length}`, copies: holders[chosen]?.length ?? 0 });
    say(note);
  }

  function layout() {
    const { width } = view;
    const wide = width >= 640;
    const area = [6, 30, width - 12, wide ? 140 : 110];
    const line = wide ? 12 : 10.5;
    const bits = area[1] + area[3] + 24;
    const shelf = bits + BITS * line + 2;
    return { wide, area, line, bits, shelf, arcs: shelf + files.length * (wide ? 13 : 11) + 8, slot: wide ? 13 : 11 };
  }

  function fit() {
    canvas.style.height = canvas.clientWidth >= 640 ? "470px" : "430px";
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  canvas.addEventListener("pointerdown", (event) => {
    tree.place(layout().area);
    const [x] = place(event, canvas);
    const id = tree.ids[Math.max(0, Math.min(tree.ids.length - 1, Math.round((x - tree.area.left) / tree.step - 0.5)))];
    search = null;
    if (gone.delete(id)) {
      network.join(id);
      note = `Peer ${binary(id, BITS)} is back. Its shelf is empty until somebody copies the names again.`;
    } else if (here().length > 1) {
      gone.add(id);
      network.leave(id);
      note = `Peer ${binary(id, BITS)} has left without a word, and its copies are gone. The others still have it in their tables, and only notice when they ask it.`;
    }
    show();
  });

  function draw() {
    const c = view.context;
    const { area, line, bits, shelf, arcs, wide, slot } = layout();
    const { height } = view;
    const t = Math.min(1, time / MOVE);
    view.clear();
    tree.place(area);
    tree.drawLines(c, { digits: false });
    const file = files[chosen];
    const holders = new Set(network.holders(file.key));
    // The key hangs into the row of the peers, at the place where a peer with this id would be.
    const kx = tree.placeOf(file.key);
    segment(c, kx, area[1] - 2, kx, tree.y(null) + 8, colors.s3, 2, [4, 4]);
    const label = wide ? `Key of ${file.name}: ${binary(file.key, BITS)}` : `Key of ${file.name}`;
    c.font = "600 12px system-ui, sans-serif";
    const half = c.measureText(label).width / 2 + 4;
    write(c, label, Math.max(half, Math.min(view.width - half, kx)), 14, { size: 12, color: colors.s3 });
    for (const id of tree.ids) {
      const left = gone.has(id);
      tree.drawLeaf(c, id, { gone: left, fill: id === search?.from ? colors.s1 : holders.has(id) ? colors.s3 : colors.shape });
      c.globalAlpha = left ? 0.35 : 1;
      tree.drawBits(c, id, 0, bits, line, holders.has(id));
      c.globalAlpha = 1;
    }
    // The shelves: one square for each name that a peer keeps, in the order of the table.
    files.forEach((entry, i) => {
      const top = shelf + i * slot;
      if (i === chosen) box(c, 2, top - 1, view.width - 4, slot, { fill: fade(colors.s3, 0.14), radius: 3 });
      for (const id of network.holders(entry.key)) {
        const w = Math.min(16, tree.step - 3);
        box(c, tree.placeOf(id) - w / 2, top + 1, w, slot - 4, { fill: i === chosen ? colors.s3 : fade(colors.muted, 0.55), radius: 2 });
      }
    });
    if (search) {
      const x0 = tree.placeOf(search.from);
      search.rounds.forEach((round, i) => {
        const part = Math.max(0, Math.min(1, t * search.rounds.length - i));
        if (part === 0) return;
        for (const { id, answered } of round) {
          const x1 = tree.placeOf(id);
          const deep = (height - arcs - 28) * (0.3 + 0.7 * Math.abs(x1 - x0) / area[2]);
          drawArc(c, x0, x1, arcs, deep, part, answered ? (holders.has(id) ? colors.s3 : colors.s2) : colors.bad, 2.2, answered ? [] : [5, 5]);
        }
      });
    }
    write(c, wide ? "Squares: copies, one row for each name of the table. Curves: questions of the blue peer. Click a peer to let it leave or come back" : "Squares: copies. Tap a peer to let it leave", 8, height - 11, { size: 11.5, align: "left", weight: 400, color: colors["ink-2"] });
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (search && time < MOVE) {
        time = Math.min(MOVE, time + dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
