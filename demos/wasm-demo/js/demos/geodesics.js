// The four steps of the heat method, from any point of a surface.

import { View, colors, draggable } from "../view.js";
import { blueToRed, glow, table } from "../fields.js";
import { SHAPES, SHAPE_VIEW, Surface, arrows, clickable, picker, plain, shapeOptions, skin } from "../surface.js";
import { Stopwatch, caption, choice, controls, digits, player, readouts, stage } from "../ui.js";
import { count, split } from "../mesh.js";

const STEPS = [["heat", "Heat"], ["direction", "Direction"], ["divergence", "Start and end"], ["distance", "Distance"]];
const FIRST = { duck: [-0.35, 0.05], knot: [0.25, -0.5], ring: [0.2, -0.5], ball: [-0.2, 0.2] };
const EDGE = 0.06;
/** Between two lines of equal distance. */
const APART = 0.1;

export function mount(root, { SurfaceDistance, pickSurface, surfaceShape }) {
  const which = choice(root, "Step", STEPS, "", (id) => steps.go(1 + STEPS.findIndex(([name]) => name === id)));
  const { left, right } = split(root);
  const view = new View(stage(left, "Distances from a point along the surface of a shape"), SHAPE_VIEW);
  const surface = new Surface(view);
  const pick = picker(view, pickSurface);
  const steps = player(left, { label: "Step", interval: 2.2, onChange: (i) => ((which.value = STEPS[i - 1]?.[0] ?? ""), show()) });
  const say = caption(left);
  const bar = controls(right);
  const shape = bar.select("Shape", shapeOptions, "duck", () => build());
  bar.button("Start somewhere else", () => (wanted = pick.anywhere(mesh)));
  const time = bar.slider("Time for the heat", { min: 0, max: 4, step: 0.1, value: 0, format: (v) => `× ${digits(10 ** v, 2)}` }, () => {
    distance.setTime(10 ** time.value);
    show();
  });
  const numbers = readouts(right, { far: "Farthest point", vertices: "Vertices", prepare: "Once for the shape", solve: "For each new start" });
  const watch = new Stopwatch();
  let mesh = null;
  let distance = null;
  let source = null;
  let wanted = null;
  let look = {};
  let dirty = true;

  function build() {
    mesh?.free();
    distance?.free();
    mesh = surfaceShape(shape.value, EDGE);
    view.target = SHAPES[shape.value].target;
    surface.setSkin(skin(mesh));
    source = pick.onScreen(mesh, ...FIRST[shape.value]) ?? pick.anywhere(mesh);
    const start = performance.now();
    distance = new SurfaceDistance(mesh, source.at);
    numbers.set({ prepare: `${(performance.now() - start).toFixed(0)} ms`, vertices: count(surface.skin.count) });
    if (time.value) distance.setTime(10 ** time.value);
    move(source);
    steps.setMax(STEPS.length);
  }

  function move(point) {
    source = point;
    watch.run(() => distance.setSource(point.at));
    numbers.set({ solve: `${watch.value.toFixed(1)} ms` });
    show();
  }

  const SHOW = {
    ""() {
      say(`How far is it from the orange point to each of the ${count(surface.skin.count)} vertices, if you have to stay on the surface?`);
      return { palette: () => plain(colors.shape), wire: true };
    },
    heat() {
      const heat = distance.heat;
      const least = heat.reduce((a, b) => Math.min(a, b), 0);
      surface.setValues(heat.map((v) => 1 - v / least));
      say(`Heat starts at the point and flows for a very short time. The colors show powers of ten: on the far side, only 10${raised(Math.round(least))} of the heat arrived. These numbers say little about the distance, but they fall in the right direction.`);
      return { palette: glow };
    },
    direction() {
      const darts = arrows(surface.skin, distance.directions, 0.13);
      surface.setValues(new Float32Array(surface.skin.count));
      say("Forget how hot it is, and keep only the direction in which each triangle gets colder. Every arrow has the length 1. The picture shows only some of them.");
      return { palette: () => plain(colors.shape), darts };
    },
    divergence() {
      surface.setValues(distance.divergence.map((v) => 0.5 + v / (1.2 * EDGE)));
      say("Count the arrows around each vertex. In red places, more of them leave than arrive, most of all at the start. In blue places, more arrive than leave. The strongest blue is where ways from two sides meet.");
      return { palette: blueToRed };
    },
    distance(far, most) {
      surface.setValues(far.map((v) => v / most));
      say(`Now find the function whose slope fits the arrows best. That is the distance. The lines are ${APART} apart. Drag the point: all four steps run again, with the same factors.`);
      return { palette: () => table(colors["seq-0"], colors["seq-1"]), lines: most / APART };
    },
  };

  function show() {
    const far = distance.distance;
    const most = far.reduce((a, b) => Math.max(a, b), 0);
    look = SHOW[which.value](far, most);
    numbers.set({ far: digits(most) });
    dirty = true;
  }

  const here = (event) => {
    wanted = pick.under(mesh, event) ?? wanted;
  };
  draggable(view, () => [{ at: source.place, move: (_, event) => here(event) }]);
  clickable(view, here);
  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (wanted) {
        move(wanted);
        wanted = null;
      }
      if (!dirty && !view.dirty) return;
      view.clear();
      surface.draw({ ...look, palette: look.palette() });
      view.dot(source.place, 7, colors.s2);
      view.flush();
      dirty = view.dirty = false;
    },
  };
}

const raised = (n) => [...String(n)].map((c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[c])).join("");
