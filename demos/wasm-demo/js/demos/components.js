// One-way streets: which places can you leave and get back to? Tarjan's walk, step by step.

import { colors, fade, mix } from "../view.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { letters, pointer, sheet } from "../flat.js";
import { groupColors } from "../clusters.js";
import { arrow, place } from "../arrows.js";

const NAMES = [..."ABCDEFGHIJ"];
const PLACES = [[0.08, 0.25], [0.29, 0.12], [0.24, 0.58], [0.47, 0.4], [0.68, 0.12], [0.68, 0.58], [0.47, 0.86], [0.9, 0.3], [0.92, 0.8], [0.1, 0.88]];
const LINKS = [[0, 1], [1, 2], [2, 0], [1, 3], [2, 6], [3, 4], [4, 5], [5, 6], [6, 3], [4, 7], [5, 8], [7, 8], [8, 7], [2, 9], [9, 6]];
const RADIUS = 20;

export function mount(root, { strongSteps }) {
  const view = sheet(root, "Places with one-way streets between them. Click two places to add a street from the first to the second one, or to remove it.", "tall");
  const { canvas } = view;
  const steps = player(root, { label: "Step", interval: 0.75, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { groups: "Groups", largest: "Places in the largest one", round: "From anywhere to anywhere" });
  const bar = controls(root);
  const options = NAMES.map((name, i) => [i, name]);
  const from = bar.select("Street from", options, 7, () => (dirty = true));
  const to = bar.select("to", options, 2, () => (dirty = true));
  const swap = bar.button("Add this street", () => toggle(Number(from.value), Number(to.value)));
  bar.button("Start again", () => {
    links = LINKS.map((link) => [...link]);
    steps.restart();
    search();
  });
  legend(root, [["s2", "The walk is here"], ["shape", "Visited, but its group is not known yet"], ["ink", "Small number: the order of the visits"]]);
  let links = LINKS.map((link) => [...link]);
  let events = [];
  let picked = -1;
  let dirty = true;

  function toggle(a, b) {
    if (a === b) return;
    const known = links.findIndex(([x, y]) => x === a && y === b);
    if (known >= 0) links.splice(known, 1);
    else links.push([a, b]);
    search();
    steps.go(events.length);
  }

  function search() {
    const flat = strongSteps(NAMES.length, Uint32Array.from(links.flat()));
    events = [];
    for (let i = 0; i < flat.length;) {
      if (flat[i] === 0) events.push({ enter: flat[i + 1], from: flat[i + 2] - 1 });
      else if (flat[i] === 1) events.push({ known: [flat[i + 1], flat[i + 2]] });
      else events.push({ group: Array.from(flat.subarray(i + 2, i + 2 + flat[i + 1])) });
      i += flat[i] === 2 ? 2 + flat[i + 1] : 3;
    }
    const groups = events.filter((event) => event.group).map((event) => event.group.length);
    numbers.set({ groups: groups.length, largest: Math.max(...groups), round: groups.length === 1 ? "yes" : "no" });
    steps.setMax(events.length);
    dirty = true;
  }

  const spots = () => PLACES.map(([x, y]) => [24 + x * (view.width - 48), 30 + y * (view.height - 60)]);
  canvas.style.cursor = "pointer";
  canvas.addEventListener("pointerdown", (e) => {
    const [x, y] = pointer(view, e);
    const far = spots().map((spot) => Math.hypot(spot[0] - x, spot[1] - y));
    const best = far.indexOf(Math.min(...far));
    if (far[best] > 30) picked = -1;
    else if (picked < 0) {
      picked = best;
      from.value = best;
    } else {
      toggle(picked, best);
      picked = -1;
    }
    dirty = true;
  });

  function describe() {
    if (picked >= 0) return `Now click the place where the street from ${NAMES[picked]} should end.`;
    if (!steps.step) return "Press Play.";
    if (steps.step === events.length) return "From each place, you can get to all places of the same color and back. Between two colors, there is no way back.";
    const now = events[steps.step - 1];
    if (now.group) {
      const names = now.group.map((i) => NAMES[i]).sort();
      return names.length === 1
        ? `There is no way from ${names[0]} back to an earlier place, and nobody else is left on the pile. ${names[0]} is a group of its own.`
        : `Everything after ${NAMES[now.group.at(-1)]} is done, and no street led back to a place before it. So all places on the pile down to ${NAMES[now.group.at(-1)]} are one group: ${names.join(", ")}.`;
    }
    if (now.known) {
      const [a, b] = now.known.map((i) => NAMES[i]);
      const open = !events.slice(0, steps.step).some((event) => event.group?.includes(now.known[1]));
      return open ? `The street from ${a} goes to ${b}, which is still on the pile. So there is a circle, and all places in it belong together.` : `The street from ${a} goes to ${b}, but that group is complete. There is no way back from there.`;
    }
    return now.from < 0 ? `Start at ${NAMES[now.enter]}, because it has no number yet.` : `Go from ${NAMES[now.from]} to ${NAMES[now.enter]}, give it the next number and put it on the pile.`;
  }

  function draw() {
    const c = view.context;
    const at = spots();
    const palette = groupColors();
    const order = new Map();
    const group = new Map();
    const tree = new Set();
    let here = -1;
    let found = 0;
    const seen = events.slice(0, steps.step);
    for (const event of seen) {
      if (event.group) {
        for (const member of event.group) group.set(member, found);
        found++;
      } else if (event.known) here = event.known[0];
      else {
        order.set(event.enter, order.size + 1);
        if (event.from >= 0) tree.add(`${event.from} ${event.enter}`);
        here = event.enter;
      }
    }
    const done = steps.step === events.length;
    const now = seen.at(-1);
    view.clear();
    for (const [a, b] of links) {
      const both = links.some(([x, y]) => x === b && y === a);
      const same = group.has(a) && group.get(a) === group.get(b);
      const current = !done && (now?.known ? now.known[0] === a && now.known[1] === b : now?.from === a && now?.enter === b);
      const color = current ? colors.s2 : same ? palette[group.get(a) % palette.length] : tree.has(`${a} ${b}`) ? fade(colors.ink, 0.7) : fade(colors.ink, 0.3);
      arrow(c, at[a], at[b], { color, width: current || same ? 3.5 : 2, radius: RADIUS, side: both ? 7 : 0, head: current || same ? 12 : 9 });
    }
    at.forEach((spot, i) => {
      const own = group.has(i) ? palette[group.get(i) % palette.length] : null;
      const fill = own ?? (order.has(i) ? mix(colors.stage, colors.shape, 0.8) : colors.stage);
      const number = order.get(i);
      place(c, spot, number ? "" : NAMES[i], { fill, text: own ? "#ffffff" : colors.ink, radius: RADIUS, stroke: i === picked || (!done && i === here) ? colors.s2 : own ?? colors.muted, width: i === picked || (!done && i === here) ? 4 : 2 });
      if (!number) return;
      const color = own ? "#ffffff" : colors.ink;
      letters(c, NAMES[i], spot[0], spot[1] - 5, { color, size: 14 });
      letters(c, String(number), spot[0], spot[1] + 9, { color, size: 11, weight: 500 });
    });
    const exists = links.some(([a, b]) => a === Number(from.value) && b === Number(to.value));
    swap.textContent = exists ? "Remove this street" : "Add this street";
    swap.disabled = from.value === to.value;
    say(describe());
  }

  search();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
