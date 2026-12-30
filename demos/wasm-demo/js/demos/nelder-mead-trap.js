// A function by McKinnon that catches the triangle: it gets flat and stops on a slope.

import { colors } from "../view.js";
import { groups } from "../fields.js";
import { drawWalk, readWalk, sizeOf } from "../triangle-walk.js";
import { SearchMap } from "../search-map.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, player, readouts } from "../ui.js";

const ROOT = Math.sqrt(33);
/** The corners of the example: (0, 0), (1, 1), and a place with which each step looks like the last one. */
const CORNERS = [[0, 0], [1, 1], [(1 + ROOT) / 8, (1 - ROOT) / 8]];
const MOST = 70;
const SMALL = 1e-4;
/** A search that ends farther away than this did not arrive. */
const FAR = 0.05;

export function mount(root, wasm) {
  const { TriangleWalk, triangleAround } = wasm;
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new SearchMap(left, wasm, "A valley that is steeper on its left side, with a triangle that gets flat before it reaches the lowest point");
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.45, onChange: () => explain() });
  const row = controls(left);
  row.button("Start again with a fresh triangle", () => restart());
  row.button("Back to the trap", () => reset());
  const out = readouts(side, { far: "Distance to the lowest point", height: "Height of the lowest corner", size: "Size of the triangle" });
  const chart = lineChart(side, { title: "Distance to the lowest point, and size of the triangle", x: "Steps", y: "Length", log: true, height: 260 });

  let corners = [];
  let walk = null;

  function reset() {
    corners = CORNERS.map((corner) => [...corner]);
    change();
  }

  /** A new triangle of normal shape at the place where the last one stopped. */
  function restart() {
    const [x, y] = walk.triangles.at(-1).corners[0];
    corners = groups(triangleAround(x, y, 0.4), 2);
    change();
    steps.play();
  }

  function change() {
    const run = new TriangleWalk("trap", new Float64Array(corners.flat()), MOST, SMALL);
    walk = readWalk(run);
    run.free();
    steps.setMax(walk.moves.length, 0);
    explain();
  }

  function explain() {
    map.view.dirty = true;
    if (!walk) return;
    const now = steps.step;
    const triangle = walk.triangles[now];
    out.set({ far: digits(triangle.far, 2), height: digits(triangle.corners[0][2]).replace("-", "−"), size: digits(sizeOf(triangle), 2) });
    const points = (values) => values.map((v, i) => [i, Math.max(v, 1e-6)]);
    chart.update({
      marker: now,
      series: [
        { name: "Distance", color: "s1", points: points(walk.triangles.map((t) => t.far)) },
        { name: "Size", color: "s2", points: points(walk.triangles.map(sizeOf)) },
      ],
    });
    const stuck = walk.triangles.at(-1).far > FAR;
    if (now < walk.moves.length) say(stuck ? "Each mirrored corner lands higher up on one of both walls, so the search always moves a corner inside. The triangle gets thinner in just the direction that leads down." : "This triangle is not flat in the direction that leads down, so it can walk.");
    else say(stuck ? "The triangle has almost disappeared, so the search would stop. But the ground still goes down here, and the lowest point is half a unit away." : "Arrived at the lowest point.");
  }

  function draw() {
    map.ground();
    drawWalk(map.view, walk, steps.step);
    if (steps.step > 0) corners.forEach((corner) => map.view.dot([...corner, 0], 4, colors.ink, { lift: 3 }));
    map.view.flush();
  }

  map.show("trap");
  map.drag(() => corners, (to, i) => {
    corners[i] = to;
    change();
  });
  reset();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
