// Three methods on the same landscape, with a start that the reader picks.

import { colors, mix } from "../view.js";
import { groups, strokePath, table } from "../fields.js";
import { Ground } from "../ground.js";
import { clickable } from "../surface.js";
import { Relief, landOptions } from "../relief.js";
import { caption, controls, digits, h } from "../ui.js";

const RUNNERS = [["plain", "Slope only", "s2"], ["momentum", "Momentum", "s1"], ["adam", "Adam", "s3"]];
const KEEP = 0.9;
/** Step size and start for each landscape, and steps until the race is over. */
const RACES = {
  hills: { rate: 0.1, start: [0.2, -1.7], steps: 200 },
  banana: { rate: 0.01, start: [-1.2, 1.9], steps: 900 },
  valley: { rate: 0.09, start: [-4, 1.8], steps: 200 },
};
const NARROW = 20;

/** Gray from the lowest to the highest place, so that the colors of the runners stand out. */
const gray = () => table(mix(colors.shape, colors.ink, 0.3), colors.shape, mix(colors.shape, colors.stage, 0.55));

const heightText = (v) => (Math.abs(v) < 1e-4 ? "below 0.0001" : digits(v).replace("-", "−"));

export function mount(root, { DescentRace, landscapePicture }) {
  const view = new Ground(root, "A landscape with three runners who look for its lowest point. Click to choose the start, and in 3D, drag to turn it.", { className: "tall", tall: 1.1 });
  const relief = new Relief(view, landscapePicture, { palette: gray });
  const say = caption(root);
  const row = controls(root);
  const land = row.select("Landscape", landOptions("hills", "banana", "valley"), "hills", () => load());
  // The slider holds the logarithm, because useful step sizes are very different.
  const rate = row.slider("Step size of all", { min: -3, max: 0, step: 0.05, value: -1, format: (v) => digits(10 ** v, 2) }, () => restart());
  const speed = row.slider("Steps per second", { min: 2, max: 120, value: 10 });
  const place = (name) => row.slider(name, { min: -2, max: 2, step: 0.05, value: 0, format: (v) => v.toFixed(2).replace("-", "−") }, () => restart());
  const [startX, startY] = [place("Start, left to right"), place("Start, front to back")];
  row.button("Start again", () => restart());
  const body = h("tbody");
  root.append(h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["", "Height now", "Way so far"].map((name) => h("th", { scope: "col" }, name)))), body));

  let race = null;
  let trails = [];
  let steps = 0;
  let wait = 0;

  function load() {
    const { rate: size, start } = RACES[land.value];
    relief.show(land.value, NARROW);
    const [left, bottom, right, top] = relief.area;
    [startX.input.min, startX.input.max, startY.input.min, startY.input.max] = [left, right, bottom, top].map((v) => v.toFixed(1));
    rate.value = Math.log10(size);
    speed.value = land.value === "banana" ? 60 : 10;
    [startX.value, startY.value] = start;
    restart();
  }

  function restart() {
    race?.free();
    race = new DescentRace(land.value, NARROW, startX.value, startY.value);
    for (const [method] of RUNNERS) race.add(method, 10 ** rate.value, KEEP);
    trails = RUNNERS.map(() => ({ points: [], length: 0, at: null }));
    steps = 0;
    wait = 0;
    note();
    say("Click on the ground to start somewhere else. In 3D, drag to turn it.");
  }

  function note() {
    const [left, bottom, right, top] = relief.area;
    groups(race.runners(), 4).forEach(([x, y, height, away], k) => {
      const trail = trails[k];
      if (trail.at) trail.length += Math.hypot(x - trail.at[0], y - trail.at[1]);
      Object.assign(trail, { height, away: away === 1, at: [x, y] });
      // Someone who left the picture is not drawn any more, but may come back.
      trail.outside = trail.away || x < left || x > right || y < bottom || y > top;
      if (!trail.outside) trail.points.push([x, y, 0]);
    });
    view.dirty = true;
  }

  function finish() {
    const best = Math.min(...trails.filter((t) => !t.away).map((t) => t.height));
    const lost = RUNNERS.filter((_, k) => trails[k].away).map(([, name]) => name);
    const deep = RUNNERS.filter((_, k) => !trails[k].away && trails[k].height < best + 0.02).map(([, name]) => name);
    if (lost.length) say(`Flown away: ${lost.join(" and ")}. The step size is too large for the steep places here.`);
    else if (deep.length === RUNNERS.length) say("All three ended at the same height. Try another start or another step size.");
    else say(`The deepest place: ${deep.join(" and ")}. That is luck as much as skill, and another start can change the order.`);
  }

  function draw() {
    view.clear();
    relief.draw();
    RUNNERS.forEach(([, , color], k) => {
      const { points, outside } = trails[k];
      if (points.length > 1) strokePath(view, points, colors[color], 3, { lift: 1 + k });
      if (points.length && !outside) view.dot(points.at(-1), 7, colors[color], { lift: 10 + k });
    });
    if (trails[0].points.length) view.dot(trails[0].points[0], 5, colors.ink, { lift: 9 });
    view.flush();
    body.replaceChildren(...RUNNERS.map(([id, name, color], k) => {
      const { height, length, away } = trails[k];
      const cell = (key, text) => h("td", { "data-value": `${key}-${id}` }, text);
      return h("tr", {}, h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name),
        cell("height", away ? "flew away" : heightText(height)), cell("way", away ? "–" : digits(length)));
    }));
  }

  clickable(view, (event) => {
    const to = view.unproject(event);
    if (view.solid && !view.shape.covers(...to)) return;
    [startX.value, startY.value] = relief.inside(to);
    restart();
  });
  load();
  return {
    redraw: draw,
    frame(dt) {
      const last = RACES[land.value].steps;
      if (steps < last) {
        for (wait += dt * speed.value; wait >= 1 && steps < last; wait--) {
          race.step();
          steps += 1;
          note();
        }
        if (steps === last) finish();
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
