// How news about a cut link travels through a network of routers, round by round.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, h, legend, player, readouts, stage } from "../ui.js";
import { cross, disc, groups, place, pointer, segment, write } from "../networks.js";

const NAMES = "ABCDEF";
// Both ends and the cost.
const LINKS = [[0, 1, 1], [1, 2, 1], [2, 3, 1], [1, 4, 2], [3, 4, 1], [3, 5, 1], [4, 5, 2]];
const PLACES = [[-1.7, 0], [-0.75, 0], [-0.05, 0.72], [0.8, 0.35], [0.05, -0.72], [1.7, -0.1]];
const NOTES = {
  vector: "Each router tells its neighbors only its own distances.",
  poisoned: "A router tells a neighbor “out of reach” for every destination that it reaches through this neighbor.",
  state: "Each router sends its own links to everyone, and computes the ways by itself.",
};

export function mount(root, { RouterNetwork }) {
  const method = choice(root, "Method", [["vector", "Distance vector"], ["poisoned", "With poisoned reverse"], ["state", "Link state"]], "vector", () => begin());
  const canvas = stage(root, "Six routers and their links. An arrow at each router shows the next hop");
  legend(root, [["s3", "Destination"], ["s1", "Knows a way, with its distance"], ["s2", "Changed in this round"], ["muted", "Knows no way"], ["bad", "Cut link"]]);
  const steps = player(root, { label: "Round", interval: 0.7, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const cutFirst = bar.button("Cut A–B", () => toggle(0));
  const cutSecond = bar.button("Cut B–C", () => toggle(1));
  const target = bar.select("Destination", [...NAMES].map((name, i) => [String(i), name]), "0", () => show());
  bar.button("Start again", () => begin());
  const numbers = readouts(root, { rounds: "Rounds until all agree", messages: "Messages", now: "Messages in this round" });
  const heading = h("h3");
  const table = h("table", { class: "rows numbers" });
  root.append(heading, h("div", { class: "wide-scroll", tabindex: "0", role: "region", "aria-label": "Distances in each round" }, table));

  const view = new View(canvas, { flat: true, fit: [2.05, 1.08] });
  let network = null;
  let up = [];
  let history = [];
  let story = "";
  let dirty = true;

  /** Distance and next hop from every router to every router. */
  const snapshot = (messages) => ({ messages, routes: NAMES.split("").map((_, to) => groups(network.routes(to), 2)) });

  function begin() {
    network?.free();
    network = new RouterNetwork(method.value, NAMES.length);
    up = LINKS.map(() => true);
    history = [snapshot(0)];
    for (const [a, b, cost] of LINKS) network.setLink(a, b, cost);
    story = "At the start, every router only knows itself.";
    settle();
  }

  function toggle(i) {
    const [a, b, cost] = LINKS[i];
    up[i] = !up[i];
    history = [snapshot(0)];
    network.setLink(a, b, up[i] ? cost : 0);
    story = `The link ${NAMES[a]}–${NAMES[b]} is ${up[i] ? "back" : "cut"}. The others do not know it yet.`;
    settle();
  }

  /** Runs until nobody has news, and plays it. */
  function settle() {
    while (!network.settled && history.length < 60) history.push(snapshot(network.round()));
    // The last rounds may only confirm that nothing changes.
    cutFirst.textContent = `${up[0] ? "Cut" : "Repair"} A–B`;
    cutSecond.textContent = `${up[1] ? "Cut" : "Repair"} B–C`;
    steps.restart();
    steps.setMax(history.length - 1);
    show();
  }

  const isNew = (round, router, to) => round > 0 && String(history[round].routes[to][router]) !== String(history[round - 1].routes[to][router]);

  function show() {
    dirty = true;
    if (!history.length) return;
    const to = Number(target.value);
    const { step } = steps;
    numbers.set({
      rounds: history.length - 1,
      messages: history.reduce((sum, round) => sum + round.messages, 0),
      now: history[step]?.messages ?? 0,
    });
    heading.textContent = `Distance to ${NAMES[to]} after each round`;
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, "Router"), ...history.map((_, i) => h("th", { "aria-current": i === step ? "true" : null }, String(i))))),
      h("tbody", {}, ...[...NAMES].map((name, router) => router === to ? "" : h("tr", {}, h("th", {}, name), ...history.map(({ routes }, i) => {
        const [distance] = routes[to][router];
        const cell = h("td", { "aria-current": i === step ? "true" : null }, distance < 0 ? "–" : String(distance));
        if (isNew(i, router, to)) cell.style.color = "var(--s2)";
        return cell;
      })))));
    const changed = [...NAMES].filter((_, router) => isNew(step, router, to));
    if (step === 0) say(`${story} ${NOTES[method.value]}`);
    else if (step === history.length - 1) say(`Nobody has news any more. That took ${history.length - 1} rounds.`);
    else say(changed.length ? `In this round, ${changed.join(", ")} changed the way to ${NAMES[to]}.` : `In this round, no way to ${NAMES[to]} changed. The messages are about other destinations.`);
  }

  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    let nearest = { d: 24 };
    LINKS.forEach(([a, b], i) => {
      const [p, q] = [a, b].map((id) => view.project([...PLACES[id], 0]));
      const d = Math.hypot(x - (p[0] + q[0]) / 2, y - (p[1] + q[1]) / 2);
      if (d < nearest.d) nearest = { d, i };
    });
    if (nearest.i !== undefined) toggle(nearest.i);
  });
  canvas.style.cursor = "pointer";

  function draw() {
    const c = view.context;
    const to = Number(target.value);
    const { step } = steps;
    const routes = history[step].routes[to];
    const at = (id) => view.project([...PLACES[id], 0]);
    const r = Math.min(24, 0.17 * view.scale);
    view.clear();
    LINKS.forEach(([a, b, cost], i) => {
      const [p, q] = [at(a), at(b)];
      const [x, y] = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
      segment(c, p[0], p[1], q[0], q[1], up[i] ? colors.shape : fade(colors.bad, 0.5), 3, up[i] ? [] : [4, 8]);
      if (up[i]) {
        disc(c, x, y, 0.45 * r, colors.stage);
        write(c, String(cost), x, y, { size: 13, color: colors["ink-2"] });
      } else cross(c, x, y, 7, colors.bad);
    });
    routes.forEach(([distance, hop], id) => {
      const [x, y] = at(id);
      const fresh = isNew(step, id, to);
      if (hop >= 0 && hop !== id) {
        const [u, v] = at(hop);
        const length = Math.hypot(u - x, v - y);
        const [ux, uy] = [(u - x) / length, (v - y) / length];
        // Two routers that point at each other get two arrows side by side.
        const [sx, sy] = [-4 * uy, 4 * ux];
        // It ends before the cost in the middle.
        const end = length / 2 - 0.55 * r;
        pointer(c, x + ux * r + sx, y + uy * r + sy, x + ux * end + sx, y + uy * end + sy, fresh ? colors.s2 : colors.s1, 3);
      }
      const color = id === to ? colors.s3 : distance < 0 ? colors.muted : fresh ? colors.s2 : colors.s1;
      disc(c, x, y, r, color, colors.stage, 3);
      write(c, NAMES[id], x, y + 0.5, { size: 15, color: "#ffffff" });
      if (id !== to) write(c, distance < 0 ? "no way" : String(distance), x, y - r - 11, { size: 14, halo: true, color: distance < 0 ? colors.muted : colors.ink });
    });
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
