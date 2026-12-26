// The shortest way between two points: straight, over the surface, and along the edges.

import { View, colors, draggable } from "../view.js";
import { barChart } from "../chart.js";
import { SHAPES, SHAPE_VIEW, Surface, picker, plain, shapeOptions, skin } from "../surface.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { length, sub, vectors } from "../math.js";
import { count, split } from "../mesh.js";

const FIRST = {
  duck: [[-0.45, -0.02], [0.48, 0.42]],
  knot: [[-0.2, -0.35], [0.3, 0.3]],
  ring: [[-0.5, -0.1], [0.5, 0.2]],
  ball: [[-0.4, -0.3], [0.4, 0.3]],
};

export function mount(root, { SurfaceDistance, pickSurface, surfaceShape }) {
  const shape = choice(root, "Shape", shapeOptions, "duck", () => build((x) => pick.onScreen(mesh, ...x), FIRST[shape.value]));
  const { left, right } = split(root);
  const view = new View(stage(left, "Two points on a shape and the ways between them"), SHAPE_VIEW);
  const surface = new Surface(view);
  const pick = picker(view, pickSurface);
  legend(left, [["s2", "Over the surface"], ["s1", "Along the edges"], ["muted", "Straight line"]]);
  const say = caption(left);
  const lengths = barChart(right, { title: "Length" });
  const bar = controls(right);
  const edge = bar.select("Triangles", [["0.2", "Large"], ["0.1", "Medium"], ["0.05", "Small"]], "0.1", () => build((p) => pick.beside(mesh, p), ends));
  bar.button("Two other points", () => (wanted = [pick.anywhere(mesh), pick.anywhere(mesh)]));
  const numbers = readouts(right, { heat: "Length from the heat method", triangles: "Triangles" });
  let mesh = null;
  let distance = null;
  let ends = [];
  let wanted = null;
  let ways = null;
  let dirty = true;

  /** Makes the shape. `find` turns the two places into points on it. */
  function build(find, places) {
    mesh?.free();
    distance?.free();
    distance = null;
    mesh = surfaceShape(shape.value, Number(edge.value));
    view.target = SHAPES[shape.value].target;
    surface.setSkin(skin(mesh));
    numbers.set({ triangles: count(surface.skin.triangles.length / 3) });
    move(places.map((place) => find(place) ?? pick.anywhere(mesh)));
  }

  function move([a, b]) {
    if (!distance) distance = new SurfaceDistance(mesh, a.at);
    else if (a !== ends[0]) distance.setSource(a.at);
    ends = [a, b];
    const [over, along] = [distance.wayTo(b.at), distance.edgesTo(b.at)];
    ways = { over: vectors(over, 1), along: vectors(along, 1) };
    lengths.update([
      { name: "Straight line", value: length(sub(a.place, b.place)), color: "muted" },
      { name: "Over the surface", value: over[0], color: "s2" },
      { name: "Along the edges", value: along[0], color: "s1" },
    ]);
    numbers.set({ heat: digits(distance.distanceTo(b.at)) });
    say(`Along the edges, the way is ${(100 * (along[0] / over[0] - 1)).toFixed(1)} % longer, because it has to zigzag. With smaller triangles, the zigzags get finer, but they do not go away.`);
    dirty = true;
  }

  const handle = (i) => ({
    at: ends[i].place,
    move(_, event) {
      const point = pick.under(mesh, event);
      if (point) wanted = ends.map((end, k) => (k === i ? point : end));
    },
  });
  draggable(view, () => [handle(0), handle(1)]);
  build((x) => pick.onScreen(mesh, ...x), FIRST[shape.value]);
  return {
    redraw: () => (dirty = true),
    frame() {
      if (wanted) {
        move(wanted);
        wanted = null;
      }
      if (!dirty && !view.dirty) return;
      view.clear();
      surface.draw({
        palette: plain(colors.shape),
        wire: true,
        ways: [{ points: ways.along, color: colors.s1, width: 3 }, { points: ways.over, color: colors.s2, width: 4 }],
      });
      view.line(ends[0].place, ends[1].place, colors.ink, 1.5, { dash: [5, 5], lift: 10 });
      ends.forEach((end, i) => {
        view.dot(end.place, 7, colors.ink, { lift: 20 });
        view.text(end.place, "AB"[i]);
      });
      view.flush();
      dirty = view.dirty = false;
    },
  };
}
