// The whole group on its way down, next to all the steps that it can make.

import { View, colors, fade } from "../view.js";
import { groups } from "../fields.js";
import { Ground } from "../ground.js";
import { TERRAINS, TerrainMap, terrainOptions } from "../terrains.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const MEMBERS = 30;

export function mount(root, wasm) {
  const { EvolutionGroup } = wasm;
  const terrain = choice(root, "Terrain", terrainOptions("canyon", "banana", "bowl", "eggs", "decoy"), "canyon", () => restart());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = ["The group", "All steps between two members"].map((name) => {
    const side = h("div", {}, h("h3", {}, name));
    split.append(side);
    return side;
  });
  const view = new Ground(left, "A terrain with all members of the group", { className: "square", tall: 0.5 });
  const cloud = new View(stage(right, "Every difference between two members as a dot around the middle", "square"), { flat: true, fit: [1, 1] });
  const map = new TerrainMap(view, wasm);
  const say = caption(root);
  const row = controls(root);
  const speed = row.slider("Rounds per second", { min: 0, max: 30, value: 4, format: (v) => (v ? String(v) : "paused") });
  row.button("Start again", () => {
    seed += 1;
    restart();
  });
  const reach = row.slider("Length of the step F", { min: 0.1, max: 1.5, step: 0.1, value: 0.7 });
  const mixing = row.slider("Chance to take a new number CR", { min: 0, max: 1, step: 0.05, value: 0.9, format: (v) => `${Math.round(100 * v)}%` });
  const out = readouts(root, { rounds: "Rounds", width: "Width of the group", won: "Members that moved in the last round", best: "Lowest so far" });

  let seed = 1;
  let group = null;
  let rounds = 0;
  let won = 0;
  let part = 0;
  let dirty = true;

  function restart() {
    map.show(terrain.value);
    group?.free();
    group = new EvolutionGroup(terrain.value, MEMBERS, seed);
    [rounds, won, part, dirty] = [0, 0, 0, true];
  }

  function draw() {
    const places = groups(group.places(), 2);
    view.clear();
    map.draw();
    places.forEach((place) => view.dot([...place, 0], 4, colors.ink, { lift: 3 }));
    view.flush();

    const steps = places.flatMap(([ax, ay], a) => places.filter((_, b) => a !== b).map(([bx, by]) => [ax - bx, ay - by]));
    const longest = steps.reduce((most, [x, y]) => Math.max(most, Math.abs(x), Math.abs(y)), 1e-300);
    cloud.clear();
    for (const [a, b] of [[[-1, 0, 0], [1, 0, 0]], [[0, -1, 0], [0, 1, 0]]]) cloud.line(a, b, colors.line, 1);
    const dots = steps.map(([x, y]) => cloud.project([(0.92 * x) / longest, (0.92 * y) / longest, 0]));
    cloud.push(1, (c) => {
      c.fillStyle = fade(colors.s1, 0.4);
      for (const [x, y] of dots) {
        c.beginPath();
        c.arc(x, y, 2.5, 0, 7);
        c.fill();
      }
    });
    cloud.text([-1, -1, 0], `Enlarged: this picture is ${digits((2 * longest) / 0.92, 2)} wide`, { dx: 12, dy: -12, color: colors.muted });
    cloud.flush();

    const width = longest;
    out.set({ rounds, width: digits(width, 2), won: rounds ? `${won} of ${MEMBERS}` : "–", best: digits(group.height, 2) });
    say(sentence(width));
  }

  function sentence(width) {
    const { half } = map;
    if (!rounds) return "At the start, the members are anywhere, and the steps between them are long and point in all directions.";
    if (width < 1e-9 * half) return `The whole group is at one place.${group.height < map.goal ? " It is the lowest point." : " But this is not the lowest point, and without differences, there are no steps any more."}`;
    if (width > 0.8 * half) return "The group is still wide, so its steps are long. Most of them lead to worse places and are refused.";
    if (terrain.value === "canyon" && mixing.value < 0.35) return "Most steps change only one number, so they leave the narrow valley and are refused. The group hardly moves.";
    if (terrain.value === "canyon" || terrain.value === "banana") return "The group lies along the valley now. So its steps also point along the valley, although nobody told it the direction.";
    return `The group gets smaller, and so do its steps. Nobody has to choose their length. The terrain is ${TERRAINS[terrain.value].about}.`;
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      part += dt * speed.value;
      for (let i = 0; i < Math.min(4, Math.floor(part)) && rounds < 1000; i++) {
        won = group.round(reach.value, mixing.value);
        rounds += 1;
        dirty = true;
      }
      if (part >= 1) part %= 1;
      if (dirty || view.dirty || cloud.dirty) draw();
      dirty = view.dirty = cloud.dirty = false;
    },
  };
}
