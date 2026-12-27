// How the shortcuts are made: places are taken out one after the other.

import { colors, fade } from "../view.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { groups, sheet } from "../flat.js";
import { label } from "../plot.js";
import { Country, road, spot } from "../roads.js";

export function mount(root, { RoadMap }) {
  const view = sheet(root, "A small country whose places are taken out one by one. Orange lines are shortcuts that replace them", "");
  const steps = player(root, { label: "Places taken out", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { left: "Places left", roads: "Roads left", shortcuts: "Shortcuts so far" });
  const bar = controls(root);
  bar.button("Another country", () => {
    seed += 1;
    steps.restart();
    load();
  });
  legend(root, [["ink", "Road"], ["s2", "Shortcut"], ["s1", "Place that is taken out now"]]);
  let seed = 3;
  let country = null;
  let [ranks, order, shortcuts] = [[], [], []];
  let dirty = true;

  function load() {
    const map = new RoadMap(4, seed);
    map.prepare();
    country = new Country(map);
    ranks = Array.from(map.ranks());
    order = [];
    ranks.forEach((rank, place) => (order[rank] = place));
    shortcuts = groups(map.shortcuts(), 3);
    map.free();
    steps.setMax(order.length);
  }

  function draw() {
    const { step } = steps;
    const c = view.context;
    const spots = country.spots(view, 24);
    const now = step ? order[step - 1] : -1;
    const done = step === order.length;
    const stays = (place) => done || ranks[place] >= step;
    view.clear();
    const left = country.roads.filter(([a, b]) => stays(a) && stays(b));
    const gone = country.roads.filter(([a, b]) => !(stays(a) && stays(b)));
    const known = shortcuts.filter(([, , over]) => ranks[over] < step);
    const useful = known.filter(([a, b]) => stays(a) && stays(b));
    const fresh = done ? [] : known.filter(([, , over]) => over === now);
    for (const [a, b] of gone) road(c, spots[a], spots[b], fade(colors.ink, 0.08), 1.5);
    for (const [a, b] of left) road(c, spots[a], spots[b], fade(colors.ink, 0.5), 1.8);
    for (const [a, b] of useful) road(c, spots[a], spots[b], colors.s2, 2);
    for (const [a, b, over] of fresh) {
      road(c, spots[a], spots[over], fade(colors.s1, 0.7), 2, [2, 5]);
      road(c, spots[over], spots[b], fade(colors.s1, 0.7), 2, [2, 5]);
      road(c, spots[a], spots[b], colors.s2, 4);
    }
    spots.forEach((at, place) => {
      if (done) spot(c, at, 3 + 8 * (ranks[place] / order.length) ** 3, colors.s1);
      else if (stays(place)) spot(c, at, 6, colors.ink);
      else if (place !== now) spot(c, at, 3, fade(colors.ink, 0.25), null);
    });
    if (now >= 0 && !done) {
      spot(c, spots[now], 8, colors.s1);
      label(c, spots[now][0] + 12, spots[now][1] - 8, `Number ${step}`);
    }
    numbers.set({ left: order.length - step, roads: done ? 0 : left.length + useful.length, shortcuts: known.length });
    say(!step
      ? "Press Play. The least important place goes first."
      : step === order.length
        ? "All places have a number now, and larger dots have a higher one. The map keeps its roads and gets all shortcuts, and each question only goes to larger dots."
        : fresh.length
          ? `This place is taken out. ${fresh.length === 1 ? "One quickest way" : `${fresh.length} quickest ways`} between its neighbors went over it, so ${fresh.length === 1 ? "a shortcut takes" : "shortcuts take"} its place.`
          : "This place is taken out. No quickest way between its neighbors needs it, so there is no new shortcut.");
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
