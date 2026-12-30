// Four searches on the same terrain. Each may look at the same number of heights.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups, strokePath } from "../fields.js";
import { Ground } from "../ground.js";
import { TERRAINS, TerrainMap, terrainOptions } from "../terrains.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const METHODS = {
  guess: { name: "Guessing", color: "muted" },
  climb: { name: "One climber", color: "s3" },
  swarm: { name: "Swarm", color: "s2" },
  evolution: { name: "Evolution", color: "s1" },
};
const IDS = Object.keys(METHODS);
const LOOKS = 2000;
/** The chart shows heights as powers of ten, from the first to the second. */
const [LEAST, MOST] = [-6, 3];

export function mount(root, wasm) {
  const { Searcher } = wasm;
  const terrain = choice(root, "Terrain", terrainOptions(...Object.keys(TERRAINS)), "eggs", () => restart());
  const split = h("div", { class: "quad" });
  root.append(split);
  const views = [];
  for (const id of IDS) {
    const side = h("div", {}, h("h3", {}, METHODS[id].name));
    split.append(side);
    views.push(new Ground(side, `${METHODS[id].name} on the terrain`, { className: "square", tall: 0.5, leader: views[0] }));
  }
  const maps = views.map((view) => new TerrainMap(view, wasm));
  const chart = new View(stage(root, "Lowest height found by each method, over the number of looks", "low"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const speed = row.slider("Looks per second", { min: 0, max: 1000, step: 20, value: 200, format: (v) => (v ? String(v) : "paused") });
  row.button("Start again", () => {
    seed += 1;
    restart();
  });
  const out = readouts(root, { looks: "Looks of each", ...Object.fromEntries(IDS.map((id) => [id, METHODS[id].name])) });

  let seed = 1;
  let searchers = [];
  let looks = 0;
  /** Lowest heights of all methods, with the number of looks. */
  let history = [];
  /** Places that the guesser and the climber have visited. */
  let trails = [];
  let dirty = true;

  function restart() {
    searchers.forEach((searcher) => searcher.free());
    searchers = IDS.map((id) => new Searcher(id, terrain.value, 2, seed));
    maps.forEach((map) => map.show(terrain.value));
    trails = IDS.map(() => []);
    [looks, history] = [0, []];
    advance(30);
  }

  function advance(until) {
    // The first two have a single place at a time, so the page writes down each step.
    for (; looks < until; looks++) {
      [0, 1].forEach((k) => {
        searchers[k].searchUntil(looks + 1);
        const [place] = groups(k ? searchers[k].best() : searchers[k].places(), 2);
        const last = trails[k].at(-1);
        if (!last || last[0] !== place[0] || last[1] !== place[1]) trails[k].push(place);
      });
    }
    [2, 3].forEach((k) => searchers[k].searchUntil(looks));
    history.push([looks, ...searchers.map((searcher) => searcher.height)]);
    dirty = true;
  }

  const found = (k) => searchers[k].height < maps[k].goal;

  function draw() {
    views.forEach((view, k) => {
      view.clear();
      maps[k].draw();
      const color = colors.ink;
      if (k === 0) {
        const dots = trails[0].map((place) => view.project([...place, 0]));
        view.push(1, (c) => {
          c.fillStyle = fade(color, 0.3);
          for (const [x, y] of dots) c.fillRect(x - 1, y - 1, 2, 2);
        });
      }
      if (k === 1) strokePath(view, trails[1], fade(color, 0.6), 1.5, { lift: 1 });
      if (k > 1) groups(searchers[k].places(), 2).forEach((place) => view.dot([...place, 0], 3, color, { lift: 3 }));
      view.dot([...searchers[k].best(), 0], 5.5, colors.s2, { lift: 4 });
      view.flush();
    });

    chart.clear();
    const plot = new Plot(chart, { x: [0, LOOKS], y: [LEAST, MOST], box: [52, 24, -14, -40] });
    const power = (v) => ({ "-6": "10⁻⁶", "-4": "10⁻⁴", "-2": "0.01", 0: "1", 2: "100" })[v];
    plot.axes({ x: "Looks", y: "Lowest height so far", ys: [-6, -4, -2, 0, 2], formatY: power });
    const goal = Math.log10(maps[0].goal);
    plot.line([[0, goal], [LOOKS, goal]], colors.muted, 1.5, [4, 4]);
    plot.label(plot.right - 4, plot.py(goal) - 6, "Found", { align: "right", color: colors.muted, light: true });
    IDS.forEach((id, k) => {
      const line = history.map((all) => [all[0], Math.max(LEAST, Math.log10(Math.max(all[k + 1], 1e-30)))]);
      plot.clip(() => plot.line(line, colors[METHODS[id].color], 2.5));
      if (line.length) plot.dot(line.at(-1), 4, colors[METHODS[id].color]);
    });
    out.set({ looks, ...Object.fromEntries(IDS.map((id, k) => [id, `${searchers[k].height < 1e-9 ? "≈ 0" : digits(searchers[k].height, 2)}${found(k) ? " ✓" : ""}`])) });
    const names = IDS.filter((_, k) => found(k)).map((id) => METHODS[id].name.toLowerCase());
    const start = `This terrain is ${TERRAINS[terrain.value].about}.`;
    if (looks < LOOKS) say(names.length ? `${start} Found so far by: ${names.join(", ")}.` : `${start} Nobody has found the lowest point yet.`);
    else say(names.length ? `Time is up. The lowest point was found by: ${names.join(", ")}. Another start can end differently.` : "Time is up, and nobody has found the lowest point. Another start can end differently.");
  }

  root.querySelector(".quad").after(h("ul", { class: "legend" }, ...IDS.map((id) => h("li", {}, h("i", { style: `background: var(--${METHODS[id].color})` }), METHODS[id].name))));
  let debt = 0;
  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (looks < LOOKS && speed.value) {
        debt += dt * speed.value;
        const now = Math.floor(debt);
        debt -= now;
        if (now) advance(Math.min(LOOKS, looks + now));
      }
      if (dirty || chart.dirty || views.some((view) => view.dirty)) draw();
      dirty = chart.dirty = false;
      views.forEach((view) => (view.dirty = false));
    },
  };
}
