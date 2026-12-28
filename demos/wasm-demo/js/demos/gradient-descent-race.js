// Three methods on the same landscape in 3D, with a start that the reader picks.

import { View, colors, mix } from "../view.js";
import { groups, table } from "../fields.js";
import { Surface, clickable, skin } from "../surface.js";
import { LANDS, landOptions } from "../relief.js";
import { caption, controls, digits, h, stage } from "../ui.js";

const RUNNERS = [["plain", "Slope only", "s2"], ["momentum", "Momentum", "s1"], ["adam", "Adam", "s3"]];
const KEEP = 0.9;
const CELLS = 100;
/** Size, step size and start for each landscape, and steps until the race is over. */
const RACES = {
  hills: { half: 2.6, rate: 0.1, start: [0.2, -2], steps: 200 },
  banana: { half: 1.9, rate: 0.01, start: [-1.2, 1.9], steps: 900 },
  valley: { half: 4.6, rate: 0.09, start: [-4, 2.2], steps: 200 },
};
const NARROW = 20;

/** Gray from the lowest to the highest place, so that the colors of the runners stand out. */
const ground = () => table(mix(colors.shape, colors.ink, 0.3), colors.shape, mix(colors.shape, colors.stage, 0.55));

const heightText = (v) => (Math.abs(v) < 1e-4 ? "below 0.0001" : digits(v).replace("-", "−"));

export function mount(root, { DescentRace, LandscapeSurface }) {
  const canvas = stage(root, "A landscape in 3D with three runners who look for its lowest point. Drag to turn it, and click to choose the start.", "tall");
  canvas.classList.add("grab");
  const view = new View(canvas, { target: [0, 0.42, 0], fit: [1.45, 1.08], yaw: 0.45, pitch: 0.95 });
  const surface = new Surface(view);
  const say = caption(root);
  const row = controls(root);
  const land = row.select("Landscape", landOptions("hills", "banana", "valley"), "hills", () => load());
  // The slider holds the logarithm, because useful step sizes are very different.
  const rate = row.slider("Step size of all", { min: -3, max: 0, step: 0.05, value: -1, format: (v) => digits(10 ** v, 2) }, () => restart());
  const speed = row.slider("Steps per second", { min: 2, max: 120, value: 10 });
  const startX = row.slider("Start, left to right", { min: -2, max: 2, step: 0.05, value: 0, format: (v) => v.toFixed(2).replace("-", "−") }, () => restart());
  const startY = row.slider("Start, front to back", { min: -2, max: 2, step: 0.05, value: 0, format: (v) => v.toFixed(2).replace("-", "−") }, () => restart());
  row.button("Start again", () => restart());
  const body = h("tbody");
  root.append(h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["", "Height now", "Way so far"].map((name) => h("th", { scope: "col" }, name)))), body));

  let shape = null;
  let race = null;
  let trails = [];
  let steps = 0;
  let wait = 0;

  function load() {
    const { half, rate: size, start } = RACES[land.value];
    const [x, y] = LANDS[land.value].target;
    shape?.free();
    shape = new LandscapeSurface(land.value, NARROW, x, y, half, CELLS);
    const made = skin({ positions: shape.positions(), indices: shape.triangles() });
    surface.setSkin(made);
    surface.setValues(Float32Array.from({ length: made.count }, (_, i) => made.positions[3 * i + 1]));
    for (const [slider, middle] of [[startX, x], [startY, y]]) [slider.input.min, slider.input.max] = [middle - half, middle + half];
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
    say("Click on the ground to start somewhere else, and drag to turn the picture.");
  }

  function note() {
    groups(race.runners(), 4).forEach(([x, y, height, away], k) => {
      const trail = trails[k];
      if (trail.at) trail.length += Math.hypot(x - trail.at[0], y - trail.at[1]);
      Object.assign(trail, { height, away: away === 1, at: [x, y] });
      const point = shape.on(x, y);
      // Someone who left the picture is not drawn any more, but may come back.
      trail.outside = trail.away || Math.max(Math.abs(point[0]), Math.abs(point[2])) > 1.02;
      if (!trail.outside) trail.points.push([point[0], point[1] + 0.012, point[2]]);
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
    surface.draw({ palette: ground(), lines: 12, ways: RUNNERS.map(([, , color], k) => ({ points: trails[k].points, color: colors[color], width: 3 })).filter(({ points }) => points.length > 1) });
    RUNNERS.forEach(([, , color], k) => {
      if (trails[k].points.length && !trails[k].outside) view.dot(trails[k].points.at(-1), 7, colors[color], { lift: 10 + k });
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
    const { origin, direction } = view.ray(event);
    const hit = shape.hit(new Float64Array(origin), new Float64Array(direction));
    if (!hit.length) return;
    [startX.value, startY.value] = hit;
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
