// BFGS step by step, and next to it the curvature that it has learned and the true one.

import { View, colors, fade } from "../view.js";
import { groups } from "../fields.js";
import { Ellipses } from "../ellipses.js";
import { PLACES, SearchMap, placeOptions, signed } from "../search-map.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";

const MOST = 200;
/** The chart ends here, in steps or in computed numbers. */
const SHOWN = { steps: 40, numbers: 200 };
const OTHERS = [
  { method: "newton", name: "Newton", color: "s2" },
  { method: "downhill", name: "Downhill", quiet: true },
];
/** Smaller distances are only rounding. */
const TINY = 1e-14;

export function mount(root, wasm) {
  const { LearnWalk } = wasm;
  const land = choice(root, "Landscape", placeOptions("banana", "rosenbrock", "hills", "four"), "banana", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));

  const map = new SearchMap(left, wasm, "A landscape with the way of BFGS and the direction of its next step");
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.9, onChange: () => explain() });

  const shapes = new Ellipses(new View(stage(side, "The learned curvature and the true curvature at the present place as two ellipses"), { flat: true, fit: [1.2, 1] }));
  legend(side, [["s1", "Learned curvature"], ["s2", "True curvature here"], ["muted", "Direction of the last step"]]);
  const out = readouts(side, { match: "Learned compared to true", asked: "Heights and slopes asked for", far: "Distance to the lowest point" });

  const row = controls(root);
  const slider = (name) => row.slider(name, { min: -5, max: 5, step: 0.05, value: 0, format: signed(2) }, () => change());
  const [startX, startY] = [slider("Start, left to right"), slider("Start, down to up")];
  const unit = choice(root, "Count", [["steps", "Steps"], ["numbers", "Numbers computed"]], "steps", () => drawChart());
  const chart = lineChart(root, { title: "Distance to the lowest point", x: "Steps, or numbers for heights, slopes and curvatures", y: "Distance", log: true, height: 240 });

  let walk = null;
  let stops = [];
  let others = [];
  let fresh = true;

  function load() {
    map.show(land.value);
    const [x0, y0, x1, y1] = map.relief.area;
    [startX.input.min, startX.input.max, startY.input.min, startY.input.max] = [x0, x1, y0, y1].map((v) => v.toFixed(1));
    [startX.value, startY.value] = PLACES[land.value].start;
    change();
  }

  function readStops(run) {
    return groups(run.stops(), 10).map(([x, y, height, steep, far, asked, dx, dy, part, numbers], steps) =>
      ({ place: [x, y], height, steep, far, asked, way: [dx, dy], part, numbers, steps }));
  }

  function change() {
    walk?.free();
    fresh = true;
    walk = new LearnWalk(land.value, "bfgs", startX.value, startY.value, MOST);
    const curvatures = groups(walk.curvatures(), 8);
    stops = readStops(walk).map((stop, i) => ({ ...stop, learned: curvatures[i].slice(0, 3), truth: curvatures[i].slice(3, 6), match: curvatures[i].slice(6) }));
    others = OTHERS.map(({ method, ...look }) => {
      const run = new LearnWalk(land.value, method, startX.value, startY.value, MOST);
      const line = { ...look, stops: readStops(run) };
      run.free();
      return line;
    });
    steps.setMax(stops.length - 1, 0);
    explain();
  }

  function drawChart() {
    if (!stops.length) return;
    const count = unit.value;
    const points = (list) => list.filter((stop) => stop[count] <= SHOWN[count] && stop.far > TINY).map((stop) => [stop[count], stop.far]);
    const lines = [{ name: "BFGS", color: "s1", stops }, ...others];
    chart.update({ marker: Math.min(stops[steps.step][count], SHOWN[count]), series: lines.map(({ stops: list, ...look }) => ({ ...look, points: points(list) })) });
  }

  function explain() {
    map.view.dirty = true;
    if (!stops.length) return;
    const now = steps.step;
    const { learned, truth, match, asked, far, part, way } = stops[now];
    const last = now === stops.length - 1;
    // Before the first step, BFGS takes the same curvature in all directions.
    const round = learned.every(Number.isFinite) ? learned : [1, 0, 1].map((v) => v * Math.max(truth[0], truth[2], 1));
    const step = now > 0 ? stops[now].place.map((v, i) => v - stops[now - 1].place[i]) : null;
    shapes.show({ truth: { curvature: truth, color: "s2" }, learned: { curvature: round, color: "s1" } }, { along: step, once: fresh });
    fresh = false;
    const parts = match.map((v) => (v >= 10 ? digits(v, 2) : v.toFixed(2)));
    const opens = truth[0] > 0 && truth[0] * truth[2] > truth[1] ** 2;
    out.set({ match: now === 0 ? "nothing learned yet" : opens ? `${parts[0]} to ${parts[1]} times` : "no bowl here", asked, far: digits(far, 2) });
    drawChart();

    const tries = walk.trials(now).length;
    if (last) return say(far < 1e-4 ? "Arrived, without ever asking for a curvature." : "The search stopped here.");
    const search = tries > 1 ? ` The line search tried ${tries} lengths and took the last one.` : "";
    if (now === 0) return say(`BFGS knows nothing yet. It starts with a circle, so the first direction is straight downhill.${search}`);
    if (!opens) return say(`The ground bends down in some direction here, so the true curvature is no closed shape. The learned one always is, and that keeps the direction downhill.${search}`);
    if (match[0] > 0.8 && match[1] < 1.25) return say(`Both shapes are almost the same now, so this step is almost the one of Newton's method.${search}`);
    if (part === 1) return say(`The slope has changed along the last step. The blue shape was corrected to explain that. The whole step of length 1 is good.`);
    return say(`The slope has changed along the last step. The blue shape was corrected to explain that.${search}`);
  }

  function draw() {
    const { view } = map;
    map.ground();
    const now = steps.step;
    const { place, way, part } = stops[now];
    map.way(stops.map((stop) => stop.place), now);
    if (now < stops.length - 1) {
      view.arrow([...place, 0], [...way.map((v) => v * part), 0], colors.s1, 3.5, 6);
      const tried = Array.from(walk.trials(now)).slice(0, -1);
      for (const t of tried) view.dot([place[0] + t * way[0], place[1] + t * way[1], 0], 3.5, fade(colors.s1, 0.55), { lift: 7 });
    }
    if (now > 0) view.dot([...stops[0].place, 0], 5, colors.ink, { lift: 8 });
    view.dot([...place, 0], 7, colors.ink, { lift: 9 });
    view.flush();
  }

  map.drag(() => [[startX.value, startY.value]], (to) => {
    [startX.value, startY.value] = to;
    change();
  });
  load();
  return {
    redraw() {
      draw();
      shapes.draw();
    },
    frame(dt) {
      steps.tick(dt);
      shapes.tick(dt);
      if (map.view.dirty) draw();
      if (shapes.view.dirty) shapes.draw();
      map.view.dirty = shapes.view.dirty = false;
    },
  };
}
