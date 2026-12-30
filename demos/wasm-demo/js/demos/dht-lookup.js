// A search in a Kademlia network, one round of questions after the other, in the tree of ids.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, disc, place, segment, write } from "../networks.js";
import { IdTree, binary, bitText, drawArc, shared } from "../id-tree.js";

const BITS = 8;
/** Peers in each bucket, and in each answer. */
const SIZE = 3;
/** How many of the known peers the table shows. */
const ROWS = 7;
/** Seconds until the questions and the answers of a round are drawn. */
const MOVE = 1.1;

export function mount(root, { DhtNetwork, idDistance, idBucket }) {
  legend(root, [["s1", "The peer that searches"], ["s3", "Target, and bits that are the same"], ["s2", "Was asked"], ["shape", "Other peers"]]);
  const both = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  both.append(left, right);
  root.append(both);
  const canvas = stage(left, "The tree of all peers. Curves at the bottom lead from the searching peer to the peers that it asks. A shaded part of the tree shows where the target must be");
  canvas.style.cursor = "pointer";
  right.append(h("h3", {}, "What the searching peer knows"));
  const body = h("tbody");
  right.append(h("div", { class: "wide-scroll" }, h("table", { class: "rows" },
    h("thead", {}, h("tr", {}, h("th", {}, "Peer"), h("th", {}, "Distance"), h("th", {}, "Asked"))), body)));
  const steps = player(root, { label: "Round", interval: MOVE + 1.9, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { left: "Peers still in question", bits: "Bits that are the same", asked: "Peers asked", needed: "Rounds needed" });
  const bar = controls(root);
  const count = bar.slider("Peers", { min: 8, max: 48, step: 4, value: 28 }, () => build());
  const parallel = bar.slider("Questions at once", { min: 1, max: 3, value: 1 }, () => build(false));
  bar.button("Other target", () => {
    const others = tree.ids.filter((id) => id !== from);
    target = others[Math.floor(Math.random() * others.length)];
    again();
  });
  bar.button("Id that no peer has", () => {
    const free = Array.from({ length: 2 ** BITS }, (_, id) => id).filter((id) => !tree.ids.includes(id));
    target = free[Math.floor(Math.random() * free.length)];
    again();
  });

  const view = new View(canvas, { flat: true });
  let network = null;
  let tree = null;
  let from = 0;
  let target = 0;
  /** One entry per round: who was asked and what they named, and what the searcher knows after it. */
  let rounds = [];
  let needed = 0;
  let time = 0;
  let dirty = true;

  const same = (id) => shared(id, target, BITS, idBucket);

  function build(fresh = true) {
    network?.free();
    network = new DhtNetwork(BITS, SIZE, parallel.value, count.value, 6);
    tree = new IdTree(Array.from(network.ids()), BITS);
    if (fresh) {
      // A long way: from one end of the tree to the longest search in the other half.
      from = tree.ids[1];
      const length = (id) => {
        const search = network.lookup(from, id);
        const { steps: result } = search;
        search.free();
        return result;
      };
      target = tree.ids.filter((id) => id >= 2 ** (BITS - 1)).reduce((best, id) => (length(id) > length(best) ? id : best));
    }
    again();
  }

  function again() {
    const search = network.lookup(from, target);
    needed = search.steps;
    const start = Array.from(search.start);
    rounds = [{ asked: [], known: start.map((id) => ({ id, round: 0 })) }];
    // After the closest peer has answered, the rest only makes sure that nobody is closer.
    for (let i = 0; i < Math.max(needed, 1) && i < search.rounds; i++) {
      const asked = Array.from(search.asked(i), (id) => ({ id, named: Array.from(search.named(i, id) ?? []) }));
      const known = rounds[i].known.map((peer) => (asked.some((a) => a.id === peer.id) ? { ...peer, round: i + 1 } : peer));
      for (const id of asked.flatMap((a) => a.named)) if (id !== from && !known.some((peer) => peer.id === id)) known.push({ id, round: 0 });
      rounds.push({ asked, known });
    }
    search.free();
    steps.restart();
    steps.setMax(rounds.length - 1);
  }

  /** The most bits that a peer has in common with the target, of those that were asked so far. */
  function progress(step) {
    const asked = rounds.slice(0, step + 1).flatMap((round) => round.asked.map((a) => a.id));
    const best = [from, ...asked].reduce((a, b) => (idDistance(b, target) < idDistance(a, target) ? b : a));
    const bits = same(best);
    const range = tree.range(target, Math.min(BITS, bits + 1));
    return { best, bits, range, left: range[1] - range[0], asked: asked.length };
  }

  function show() {
    time = 0;
    dirty = true;
    const step = Math.min(steps.step, rounds.length - 1);
    const now = progress(step);
    numbers.set({ left: now.left, bits: `${now.bits} of ${BITS}`, asked: now.asked, needed });
    const known = [...rounds[step].known].sort((a, b) => idDistance(a.id, target) - idDistance(b.id, target));
    const row = ({ id, round }) => h("tr", { "aria-current": round === step && step ? "true" : null },
      h("td", {}, bitText(id, BITS, same(id))), h("td", {}, String(idDistance(id, target))), h("td", {}, round ? `Round ${round}` : "–"));
    body.replaceChildren(
      h("tr", { class: "target" }, h("td", {}, bitText(target, BITS, BITS)), h("td", {}, "0"), h("td", {}, "Target")),
      ...known.slice(0, ROWS).map(row),
      ...(known.length > ROWS ? [h("tr", {}, h("td", { colspan: 3 }, `and ${known.length - ROWS} more, farther away`))] : []));
    say(explain(step, now));
  }

  function explain(step, now) {
    const here = tree.ids.includes(target);
    const there = now.left === 1 ? "Only 1 peer is" : `${now.left} peers are`;
    if (step === 0) return `Peer ${binary(from, BITS)} searches for ${binary(target, BITS)}. It shares ${now.bits} ${now.bits === 1 ? "bit" : "bits"} with the target, so the target is in the shaded part with ${now.left} of ${tree.ids.length} peers. From each such part, it knows up to ${SIZE} peers.`;
    const { asked } = rounds[step];
    const names = asked.map((a) => binary(a.id, BITS)).join(" and ");
    const start = `Round ${step}: it asks ${names}, the ${asked.length === 1 ? "closest peer" : "closest peers"} that it knows.`;
    if (now.bits === BITS) return `${start} That is the target. ${step} ${step === 1 ? "round was" : "rounds were"} enough for ${tree.ids.length} peers.`;
    if (step === rounds.length - 1) return `${start} Nobody can name a closer peer, so this is the closest one to the id.${here ? "" : " No peer has the id itself, but a value with this key would be stored here."}`;
    return `${start} ${asked.length === 1 ? "It shares" : "The best one shares"} ${now.bits} bits with the target, and names peers that share even more. ${there} left in this part of the tree.`;
  }

  function layout() {
    const { width, height } = view;
    const wide = width >= 520;
    const line = wide ? 12 : 11;
    const area = [6, 26, width - 12, wide ? 168 : 140];
    const bits = area[1] + area[3] + 24;
    return { wide, area, line, bits, arcs: bits + BITS * line + 4, height };
  }

  function fit() {
    canvas.style.height = canvas.clientWidth >= 520 ? "430px" : "370px";
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  canvas.addEventListener("pointerdown", (event) => {
    tree.place(layout().area);
    const [x] = place(event, canvas);
    const id = tree.ids[Math.max(0, Math.min(tree.ids.length - 1, Math.round((x - tree.area.left) / tree.step - 0.5)))];
    if (id === from) return;
    target = id;
    again();
  });

  function draw() {
    const c = view.context;
    const { area, line, bits, arcs, height, wide } = layout();
    const step = Math.min(steps.step, rounds.length - 1);
    const t = Math.min(1, time / MOVE);
    view.clear();
    tree.place(area);
    // The part where the target must be, and more lightly the one before it.
    const below = arcs - tree.y(null) - 6;
    if (step > 0) tree.shade(c, progress(step - 1).range, fade(colors.s3, 0.08), below);
    if (step === 0 || t >= 0.6) tree.shade(c, progress(step).range, fade(colors.s3, 0.16), below);
    tree.drawLines(c, { digits: wide });
    const { known } = rounds[step];
    const named = new Set(rounds[step].asked.flatMap((a) => a.named));
    for (const id of tree.ids) {
      const entry = known.find((peer) => peer.id === id);
      const asked = entry?.round > 0 && (entry.round < step || t >= 0.5);
      const fill = id === from ? colors.s1 : asked ? colors.s2 : id === target ? colors.s3 : colors.shape;
      const isKnown = entry && (rounds[Math.max(0, step - 1)].known.some((peer) => peer.id === id) || t >= 0.8);
      tree.drawLeaf(c, id, { fill, ring: id === target ? colors.s3 : isKnown ? colors.ink : colors.stage, width: id === target ? 3.5 : isKnown ? 2 : 1 });
      tree.drawBits(c, id, id === from || entry || id === target ? same(id) : 0, bits, line, id === target);
    }
    if (!tree.ids.includes(target)) {
      const x = tree.placeOf(target);
      segment(c, x, tree.y(null) - 14, x, arcs - 8, colors.s3, 2.5, [4, 4]);
    }
    // Curves for the questions, with the number of their round, and dots for the peers that were named.
    const x0 = tree.placeOf(from);
    const depth = height - arcs - 26;
    for (let round = 1; round <= step; round++) {
      for (const { id } of rounds[round].asked) {
        const x1 = tree.placeOf(id);
        const deep = depth * (0.35 + 0.65 * Math.abs(x1 - x0) / area[2]);
        const part = round < step ? 1 : Math.min(1, t / 0.5);
        const color = round === step ? colors.s2 : fade(colors.s2, 0.45);
        drawArc(c, x0, x1, arcs, deep, part, color, round === step ? 3 : 2);
      }
    }
    if (step > 0 && t >= 0.5) {
      for (const id of named) {
        if (id === from) continue;
        for (const { id: asked, named: list } of rounds[step].asked) if (list.includes(id)) drawArc(c, tree.placeOf(asked), tree.placeOf(id), arcs, 12 + 0.12 * Math.abs(tree.placeOf(asked) - tree.placeOf(id)), Math.min(1, (t - 0.5) / 0.4), colors.ink, 1.5, [2, 4]);
      }
    }
    // The number of the round stands where its curve ends.
    for (let round = 1; round <= step; round++) {
      if (round === step && t < 0.5) break;
      const r = Math.min(9, 0.4 * tree.step + 2.5);
      for (const { id } of rounds[round].asked) {
        disc(c, tree.placeOf(id), arcs + 3, r, colors.stage, colors.s2, 1.5);
        write(c, String(round), tree.placeOf(id), arcs + 3.5, { size: 1.3 * r });
      }
    }
    write(c, wide ? "Tree of all ids: bit 0 left, bit 1 right. Click a peer to search for it" : "Tap a peer to search for it", 8, 13, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    if (step > 0) write(c, wide ? "Solid: questions, with the number of the round. Dotted: peers that were named" : "Solid: questions. Dotted: named peers", 8, height - 11, { size: 11.5, align: "left", weight: 400, color: colors["ink-2"] });
    else drawBuckets(c, arcs, wide);
  }

  /** Before the first question: which parts of the tree the searcher knows somebody from. */
  function drawBuckets(c, top, wide) {
    let level = 0;
    for (let i = BITS - 1; i >= 0; i--) {
      const [low, high] = tree.range(from ^ (1 << i), BITS - i);
      if (high <= low) continue;
      const known = network.bucket(from, i).length;
      const [x0, x1] = [tree.x(low - 0.5) + 2, tree.x(high - 0.5) - 2];
      box(c, x0, top + 4, x1 - x0, 5, { fill: colors.s1, radius: 2.5 });
      const text = x1 - x0 > 150 ? `knows ${known} of these ${high - low}` : `${known} of ${high - low}`;
      write(c, text, Math.max(22, Math.min(view.width - 22, (x0 + x1) / 2)), top + 22 + (x1 - x0 < 46 ? 16 * (level++ % 3) : 0), { size: wide ? 12 : 11, weight: 400, color: colors["ink-2"] });
    }
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (time < MOVE) {
        time = Math.min(MOVE, time + dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
