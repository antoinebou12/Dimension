// Questions to a road map: the quickest way between two places, found in three ways.

import { colors, fade } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts } from "../ui.js";
import { pointer, sheet } from "../flat.js";
import { Country, drawRoads, drawTrip, road, spot } from "../roads.js";

const METHODS = [["ahead", "Dijkstra"], ["both", "From both sides"], ["shortcuts", "With shortcuts"]];
const ROWS = 17;

export function mount(root, { RoadMap }) {
  const method = choice(root, "Search", METHODS, "shortcuts", () => {
    steps.restart();
    ask();
  });
  const view = sheet(root, "A map with villages, roads and highways. Drag the start or the goal to another place. With the keyboard, the arrow keys move the goal.", "tall");
  const { canvas } = view;
  const steps = player(root, { label: "Place", interval: 0.02, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { ahead: "Dijkstra looks at", both: "From both sides", shortcuts: "With shortcuts", time: "Travel time" });
  const bar = controls(root);
  bar.button("Another country", () => {
    seed += 1;
    load();
  });
  legend(root, [["good", "Start"], ["bad", "Goal"], ["s1", "Looked at from the start"], ["s3", "Looked at from the goal"], ["s2", "The quickest way"]]);
  let seed = 5;
  let map = null;
  let country = null;
  let ranks = [];
  let ends = [0, 0];
  let trip = null;
  let work = {};
  let held = null;
  let dirty = true;

  function load() {
    map?.free();
    map = new RoadMap(ROWS, seed);
    map.prepare();
    ranks = map.ranks();
    country = new Country(map);
    ends = [closest([0.2, 0.8]), closest([1.75, 0.2])];
    steps.restart();
    ask();
  }

  /** The place that is closest to a point of the country. */
  const closest = ([x, y]) => {
    const far = country.places.map((p) => Math.hypot(p[0] - x, p[1] - y));
    return far.indexOf(Math.min(...far));
  };

  function ask() {
    for (const [name] of METHODS) {
      map.search(...ends, name);
      const [ahead, back] = [Array.from(map.ahead()), Array.from(map.back())];
      work[name] = ahead.length + back.length;
      if (name === method.value) trip = { ahead, back, path: Array.from(map.path()), length: map.length };
    }
    numbers.set({ ...work, time: `${digits(100 * trip.length)} min` });
    steps.setMax(work[method.value]);
    dirty = true;
  }

  const under = (e) => {
    const at = pointer(view, e);
    const far = country.spots(view).map(([x, y]) => Math.hypot(at[0] - x, at[1] - y));
    return far.indexOf(Math.min(...far));
  };
  function move(end, place) {
    if (ends.includes(place)) return;
    ends[end] = place;
    ask();
    steps.go(work[method.value]);
  }
  canvas.style.touchAction = "none";
  canvas.style.cursor = "grab";
  canvas.addEventListener("pointerdown", (e) => {
    const at = pointer(view, e);
    const spots = country.spots(view);
    const far = ends.map((end) => Math.hypot(spots[end][0] - at[0], spots[end][1] - at[1]));
    held = far[0] < far[1] ? 0 : 1;
    canvas.setPointerCapture(e.pointerId);
    move(held, under(e));
  });
  canvas.addEventListener("pointermove", (e) => held !== null && move(held, under(e)));
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => (held = null));
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!by) return;
    e.preventDefault();
    const [x, y] = country.places[ends[1]];
    move(1, closest([x + (1.2 * by[0]) / ROWS, y + (1.2 * by[1]) / ROWS]));
  });

  function describe() {
    if (!steps.step) return "Press Play.";
    if (steps.step < work[method.value]) {
      return {
        ahead: "Dijkstra goes in all directions, like water, until it gets to the goal.",
        both: "Two searches take turns, one from the start and one from the goal. They meet in the middle.",
        shortcuts: "Both searches only go to more important places. Larger dots are more important.",
      }[method.value];
    }
    const share = (100 * work[method.value]) / work.ahead;
    return `The quickest way takes ${digits(100 * trip.length)} minutes. ${method.value === "ahead" ? "To know that, Dijkstra looked at all places that are closer than the goal." : `This search looked at ${Math.round(share)}% of the places that Dijkstra looks at, and it finds the same way.`}`;
  }

  function draw() {
    const c = view.context;
    const spots = country.spots(view);
    view.clear();
    drawRoads(c, country, spots);
    // Both searches take turns, until one of them has nothing left.
    const { step } = steps;
    const ahead = Math.max(Math.min(trip.ahead.length, Math.ceil(step / 2)), step - trip.back.length);
    const back = step - ahead;
    const most = country.places.length;
    for (const [places, color] of [[trip.ahead.slice(0, ahead), colors.s1], [trip.back.slice(0, back), colors.s3]]) {
      for (const place of places) {
        const size = method.value === "shortcuts" ? 3 + 5 * (ranks[place] / most) ** 6 : 4;
        spot(c, spots[place], size, color, fade(colors.stage, 0.8));
      }
    }
    if (step >= work[method.value]) drawTrip(c, trip.path, spots);
    ends.forEach((end, i) => spot(c, spots[end], 9, i ? colors.bad : colors.good));
    say(describe());
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(method.value === "shortcuts" ? dt / 4 : dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
