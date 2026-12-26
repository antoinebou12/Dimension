// The table of a router as a trie, and the walk of one address through it.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, disc, field, groups, problem, segment, write } from "../networks.js";

const ROUTES = [
  ["0.0.0.0/0", 1], ["192.0.2.0/24", 3], ["198.51.100.0/24", 2], ["198.51.100.128/25", 3],
  ["198.51.100.192/26", 4], ["203.0.113.0/24", 2], ["203.0.113.64/28", 4],
];
const EXAMPLES = ["198.51.100.200", "198.51.100.150", "203.0.113.70", "192.0.2.77", "10.1.2.3"];
const CABLES = { 1: "s1", 2: "s2", 3: "s3", 4: "low" };

export function mount(root, { RouteTrie, addressNumber }) {
  const canvas = stage(root, "The trie from the left to the right, with the way of the address");
  legend(root, [["ink", "Way of the address"], ["muted", "Other routes"], ...Object.entries(CABLES).map(([n, color]) => [color, `Cable ${n}`])]);
  const steps = player(root, { label: "Bit", interval: 0.18, onChange: () => show() });
  const say = caption(root);
  const row = h("div", { class: "main-side" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);

  const bar = controls(left);
  const address = field(bar, "Address of the packet", EXAMPLES[0], () => look());
  bar.button("Another address", () => {
    const next = EXAMPLES[(EXAMPLES.indexOf(address.value) + 1) % EXAMPLES.length];
    address.value = next;
    look();
    if (steps.step > 0) steps.go(0);
    steps.play();
  });
  const adding = controls(left);
  const prefix = field(adding, "New route", "198.51.100.200/32", () => complain(""));
  const cable = adding.select("Cable", [1, 2, 3, 4].map((n) => [String(n), `Cable ${n}`]), "1");
  adding.button("Add", () => {
    try {
      trie.add(prefix.value.trim(), Number(cable.value));
    } catch (error) {
      prefix.fail(true);
      complain(String(error));
      return;
    }
    prefix.fail(false);
    const at = routes.findIndex(([text]) => text === prefix.value.trim());
    if (at >= 0) routes.splice(at, 1);
    routes.push([prefix.value.trim(), Number(cable.value)]);
    build();
  });
  const complain = problem(left);
  const numbers = readouts(left, { best: "Longest match", cable: "Goes to", depth: "Steps", nodes: "Nodes in the trie" });
  const table = h("table", { class: "rows" });
  right.append(h("h3", {}, "Routes"), table);

  const view = new View(canvas, { flat: true });
  const trie = new RouteTrie();
  const routes = ROUTES.map((route) => [...route]);
  for (const [text, hop] of routes) trie.add(text, hop);
  let nodes = [];
  let walk = [];
  let bits = 0;
  let dirty = true;

  /** Reads the trie and gives each leaf its own row. */
  function build() {
    nodes = groups(trie.nodes(), 5).map(([id, above, depth, hop, bit]) => ({ id, above, depth, hop, bit, below: [] }));
    const byId = new Map(nodes.map((node) => [node.id, node]));
    for (const node of nodes) byId.get(node.above)?.below.push(node);
    let rows = 0;
    // Children come after their parents, so the way back has every child first.
    for (const node of nodes) if (!node.below.length) node.row = rows++;
    for (const node of nodes.toReversed()) if (node.below.length) node.row = node.below.reduce((sum, b) => sum + b.row, 0) / node.below.length;
    nodes.rows = rows;
    nodes.byId = byId;
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, "Prefix"), h("th", {}, "Cable"), h("th", {}, ""))),
      h("tbody", {}, ...routes.map(([text, hop], i) =>
        h("tr", { "data-route": text }, h("td", { class: "mono" }, text), h("td", {}, h("i", { class: "key", style: `background: var(--${CABLES[hop]})` }), String(hop)),
          h("td", {}, h("button", { type: "button", "aria-label": `Remove the route ${text}`, onclick: () => remove(i) }, "Remove"))))));
    look();
  }

  function remove(i) {
    trie.remove(routes[i][0]);
    routes.splice(i, 1);
    build();
  }

  function look() {
    try {
      const ids = Array.from(trie.walk(address.value.trim()));
      bits = addressNumber(address.value.trim());
      walk = ids.map((id) => nodes.byId.get(id));
      address.fail(false);
      complain("");
    } catch (error) {
      address.fail(true);
      complain(`${error}`);
      return;
    }
    steps.setMax(walk.length - 1, walk.length - 1);
    show();
  }

  /** The last route on the way, up to a step. */
  const best = (step) => walk.slice(0, step + 1).findLast((node) => node.hop >= 0);
  const prefixOf = (node) => routes.find(([text]) => Number(text.split("/")[1]) === node.depth && trie.lookup(address.value.trim()) !== undefined && inside(text))?.[0];
  /** Whether a route contains the address. */
  const inside = (text) => {
    const [start, length] = [addressNumber(text.split("/")[0]), Number(text.split("/")[1])];
    return length === 0 || start >>> (32 - length) === bits >>> (32 - length);
  };

  function show() {
    dirty = true;
    if (!walk.length) return;
    const { step } = steps;
    const now = walk[step];
    const found = best(step);
    const text = found && prefixOf(found);
    const end = step === walk.length - 1;
    numbers.set({ best: text ?? "none", cable: found ? `Cable ${found.hop}` : "nowhere", depth: step, nodes: nodes.length });
    for (const line of table.querySelectorAll("[data-route]")) line.toggleAttribute("aria-current", line.dataset.route === text);
    if (end) {
      const all = trie.lookup(address.value.trim());
      say(all ? `The trie ends here, so the last route on the way wins: ${all}. The packet goes to cable ${found.hop}.` : "The trie ends here, and there was no route on the way. The router drops the packet.");
    } else if (now.hop >= 0) say(`${step} bits fit so far, and a route ends here: ${text}. Keep it, and look for a longer one.`);
    else say(`Bit ${step + 1} of the address is ${(bits >>> (31 - step)) & 1}. There is a node for it, so go on.`);
  }

  function draw() {
    const c = view.context;
    const { step } = steps;
    view.clear();
    const [x0, x1, top, bottom] = [22, view.width - 22, 58, view.height - 24];
    const at = (node) => [x0 + ((x1 - x0) * node.depth) / 32, nodes.rows > 1 ? top + ((bottom - top) * node.row) / (nodes.rows - 1) : (top + bottom) / 2];
    for (const depth of [0, 8, 16, 24, 32]) {
      const x = x0 + ((x1 - x0) * depth) / 32;
      segment(c, x, 36, x, view.height - 8, colors.line, 1);
      write(c, `/${depth}`, x, view.height - 8, { size: 11, color: colors.muted, weight: 400, halo: true });
    }
    // The bits of the address, one for each step to the right.
    const cell = (x1 - x0) / 32;
    for (let i = 0; i < 32; i++) {
      const used = i < step;
      box(c, x0 + i * cell + 0.5, 10, cell - 1, 20, { fill: used ? colors.ink : fade(colors.shape, 0.25), radius: 2 });
      write(c, String((bits >>> (31 - i)) & 1), x0 + (i + 0.5) * cell, 20.5, { mono: true, size: Math.min(13, cell * 0.8 + 2), color: used ? colors.stage : colors.muted });
    }
    const onWay = new Set(walk.slice(0, step + 1));
    for (const node of nodes) {
      const above = nodes.byId.get(node.above);
      if (!above) continue;
      const [[x, y], [u, v]] = [at(above), at(node)];
      const on = onWay.has(node);
      segment(c, x, y, u, v, on ? colors.ink : fade(colors.muted, 0.55), on ? 3 : 1.5);
    }
    const r = Math.min(8, 0.6 * cell);
    for (const node of nodes) {
      const [x, y] = at(node);
      if (node.hop < 0) {
        if (node.below.length > 1 || node === walk[step]) disc(c, x, y, 3, onWay.has(node) ? colors.ink : colors.muted);
        continue;
      }
      const winner = best(step) === node;
      const color = colors[CABLES[node.hop]];
      if (winner) disc(c, x, y, r + 6, fade(color, 0.35));
      disc(c, x, y, r, color, colors.stage, 0.25 * r);
      if (r > 7) write(c, String(node.hop), x, y + 0.5, { size: 11, color: "#ffffff" });
    }
    const [x, y] = at(walk[step]);
    if (walk[step].hop < 0) disc(c, x, y, 5, colors.ink, colors.stage);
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
