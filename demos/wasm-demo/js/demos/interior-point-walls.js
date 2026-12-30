// How the number of steps grows with the number of walls, for both walks.

import { colors, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { RegionMap, degrees, radians } from "../region-map.js";
import { lineChart } from "../chart.js";
import { caption, controls, h, legend, readouts } from "../ui.js";

const COUNTS = [4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 400];
/** Both walks count as done when they are this close to the best cost. */
const CLOSE = 1e-6;

export function mount(root, { Region }) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "pair" }, left, side));
  const map = new RegionMap(left, "A region with many walls, with both walks from the far side to the cheapest place", "");
  legend(left, [["s1", "Through the inside"], ["s2", "Along the corners"]]);
  const chart = lineChart(side, { title: "Steps until the cost is right to 0.000001", x: "Walls", y: "Steps", height: 240 });
  const out = readouts(side, { inside: "Through the inside", corners: "Along the corners" });
  const say = caption(root);
  const row = controls(root);
  const count = row.slider("Number of walls", { min: 0, max: COUNTS.length - 1, value: 6, format: (v) => COUNTS[v] }, () => change());
  const turn = row.slider("Direction where it gets cheaper", { min: 0, max: 359, value: 20, format: (v) => `${v}°` }, () => compute());

  let region = null;
  let results = [];
  let walks = { inside: [], corners: [] };

  /** Both walks start on the side that is most expensive. */
  function walk(walls) {
    const shape = new Region("many", walls, radians(turn.value));
    const [x, y] = shape.best();
    const inside = groups(shape.walk(-0.9 * x, -0.9 * y, 0.5, 0.1, 100), 8).map(([a, b, , , above]) => [a, b, above]);
    const corners = groups(shape.corners(-x, -y), 3);
    const steps = (stops) => stops.findIndex(([, , above]) => above < CLOSE);
    return { shape, inside, corners, steps: [steps(inside), steps(corners)] };
  }

  function compute() {
    results = COUNTS.map((walls) => {
      const { shape, steps } = walk(walls);
      shape.free();
      return [walls, ...steps];
    });
    change();
  }

  function change() {
    if (!results.length) return;
    region?.free();
    const walls = COUNTS[count.value];
    const { shape, ...found } = walk(walls);
    region = shape;
    walks = found;
    map.show(region, radians(turn.value));
    const [, inside, corners] = results[count.value];
    out.set({ inside: `${inside} steps`, corners: `${corners} steps` });
    chart.update({
      marker: walls,
      series: [
        { name: "Inside", color: "s1", points: results.map(([n, steps]) => [n, steps]) },
        { name: "Corners", color: "s2", points: results.map(([n, , steps]) => [n, steps]) },
      ],
    });
    say(`With ${walls} walls, the corner walk passes ${corners} ${corners === 1 ? "edge" : "edges"}. The other walk does not see single walls. It feels all of them together, and that hardly changes with their number.`);
  }

  function draw() {
    const { view } = map;
    map.ground(0.02);
    strokePath(view, walks.corners, colors.s2, 4.5, { lift: 3 });
    // Dots on hundreds of corners would only be a thicker line.
    if (walks.corners.length < 40) walks.corners.forEach(([x, y]) => view.dot([x, y, 0], 4.5, colors.s2, { lift: 4 }));
    strokePath(view, walks.inside, fade(colors.s1, 0.9), 3, { lift: 6 });
    walks.inside.forEach(([x, y]) => view.dot([x, y, 0], 5, colors.s1, { lift: 7 }));
    map.star();
    view.flush();
  }

  map.drag((angle) => {
    turn.value = degrees(angle);
    compute();
  });
  compute();
  return {
    redraw: draw,
    frame() {
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
