// Hidden groups: does the search find them again?

import { caption, controls, digits, readouts } from "../ui.js";
import { groups, sheet } from "../flat.js";
import { drawFriends, fit, movesOf, paintGroups, sizes } from "../friends.js";

const [GROUPS, SIZE, FRIENDS] = [4, 14, 8];
const PEOPLE = GROUPS * SIZE;
const TRUTH = Array.from({ length: PEOPLE }, (_, i) => Math.floor(i / SIZE));
const NAMES = TRUTH.map((group) => "ABCD"[group]);

export function mount(root, { FriendNet }) {
  const view = sheet(root, "People in four hidden groups A to D. The colors show the groups that the search found", "tall");
  const say = caption(root);
  const numbers = readouts(root, { found: "Groups found", right: "People in the right group", score: "Better than chance", truth: "Hidden groups have" });
  const bar = controls(root);
  const outside = bar.slider("Friends in other groups", { min: 0, max: 80, step: 5, value: 15, format: (v) => `${v}%` }, () => begin());
  bar.button("Other people", () => {
    seed += 1;
    begin();
  });
  let seed = 1;
  let [net, links, found] = [null, [], []];
  let dirty = true;

  function begin() {
    net?.free();
    net = FriendNet.groups(GROUPS, SIZE, FRIENDS, outside.value / 100, seed);
    links = groups(net.links(), 2);
    found = movesOf(net, PEOPLE, 1).at(-1);
    for (let i = 0; i < 40; i++) net.step();
    // The people of a found group who are most often from one hidden group are right.
    const votes = new Map();
    found.forEach((group, i) => {
      const vote = votes.get(group) ?? votes.set(group, Array(GROUPS).fill(0)).get(group);
      vote[TRUTH[i]]++;
    });
    const right = [...votes.values()].reduce((sum, vote) => sum + Math.max(...vote), 0) / PEOPLE;
    const [score, truth] = [found, TRUTH].map((all) => net.modularity(Uint32Array.from(all)));
    numbers.set({ found: sizes(found).size, right: `${Math.round(100 * right)}%`, score: digits(score, 2), truth: digits(truth, 2).replace("-", "−") });
    say(right > 0.97
      ? "Most friends are in the same group, so the search finds the hidden groups again."
      : score > truth + 0.02
        ? "The search found groups that are better than the hidden ones, but only by its own measure. It found patterns that came by chance."
        : "Some people have more friends in another group than in their own, so they are put there.");
    dirty = true;
  }

  function draw() {
    view.clear();
    drawFriends(view.context, fit(net.spots(), view), links, found, paintGroups(found, found), NAMES, view.width > 560 ? 11 : 8);
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (net.heat > 1e-3) {
        net.step();
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
