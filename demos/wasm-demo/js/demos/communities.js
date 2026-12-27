// The groups in a karate club, found move by move, while the picture arranges itself.

import { caption, controls, digits, legend, player, readouts } from "../ui.js";
import { groups, sheet } from "../flat.js";
import { drawFriends, fit, movesOf, paintGroups, sizes } from "../friends.js";

const PEOPLE = 34;
const NAMES = Array.from({ length: PEOPLE }, (_, i) => String(i + 1));

export function mount(root, { FriendNet }) {
  const view = sheet(root, "The 34 members of a karate club with lines between friends. People of the same color are in one group", "tall");
  const steps = player(root, { label: "Move", interval: 0.12, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { groups: "Groups", score: "Better than chance", inside: "Friendships inside of a group" });
  const bar = controls(root);
  const sharp = bar.slider("How fine", { min: 0.2, max: 2.5, step: 0.1, value: 1 }, () => {
    search();
    steps.go(moves.length - 1);
  });
  bar.button("Another picture", () => {
    seed += 1;
    begin();
  });
  legend(root, [["shape", "Still alone"], ["s1", "Each color is a group"]]);
  let seed = 2;
  let net = null;
  let links = [];
  let moves = [];
  let dirty = true;

  function begin() {
    net?.free();
    net = FriendNet.karate(seed);
    links = groups(net.links(), 2);
    // Most of the way is boring. The rest is fun to watch.
    for (let i = 0; i < 25; i++) net.step();
    search();
  }

  function search() {
    moves = movesOf(net, PEOPLE, sharp.value);
    steps.setMax(moves.length - 1);
    dirty = true;
  }

  function draw() {
    const now = moves[steps.step];
    const count = sizes(now);
    view.clear();
    drawFriends(view.context, fit(net.spots(), view), links, now, paintGroups(now, moves.at(-1)), NAMES, view.width > 560 ? 12 : 9);
    const inside = links.filter(([a, b]) => now[a] === now[b]).length;
    numbers.set({ groups: count.size, score: digits(net.modularity(Uint32Array.from(now)), 3).replace("-", "−"), inside: `${inside} of ${links.length}` });
    const done = steps.step === moves.length - 1;
    say(!steps.step
      ? "At first, each person is a group."
      : done
        ? `No move makes the groups better any more. There are ${count.size}. Person 1 and person 34 were the trainer and the head of the club. They fell out, and the club split.`
        : "One person after the other changes to the group of a friend, if that brings the most. Later, whole groups move together.");
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (net.heat > 1e-3) {
        net.step();
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
