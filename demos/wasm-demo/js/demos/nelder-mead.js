// The triangle of Nelder and Mead in a landscape: which corner goes, and where it goes to.

import { colors } from "../view.js";
import { groups } from "../fields.js";
import { MOVES, drawWalk, readWalk, sizeOf } from "../triangle-walk.js";
import { PLACES, SearchMap, placeOptions } from "../search-map.js";
import { lineChart } from "../chart.js";
import { algorithm, caption, choice, controls, digits, h, legend, player, readouts } from "../ui.js";

const MOST = 300;
const SMALL = 1e-7;
const LINES = [
  [0, "mirror the highest corner", "At the middle of the other two"],
  [0, "*if* it is the lowest now: go twice as far"],
  [0, "*else if* it is lower than one of the other two: stay there"],
  [0, "*else if* it is lower than before: go back half of the way"],
  [0, "*else*: go to a place inside of the triangle"],
  [0, "*if* that did not help: shrink to the lowest corner"],
];

export function mount(root, wasm) {
  const { TriangleWalk, triangleAround, trianglePlan } = wasm;
  const land = choice(root, "Landscape", placeOptions("banana", "rosenbrock", "hills", "four"), "banana", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new SearchMap(left, wasm, "A landscape with a triangle that walks to a lowest point");
  legend(left, [["s1", "Triangle now"], ["s2", "Highest corner"], ["s3", "Next triangle"], ["muted", "Tried places"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.75, onChange: () => explain() });

  const lines = LINES.map((line) => [...line]);
  const mark = algorithm(side, lines);
  const out = readouts(side, { low: "Lowest corner", high: "Highest corner", asked: "Heights asked for", size: "Size of the triangle", far: "Distance to the lowest point" });
  const row = controls(root);
  const size = row.slider("Size of the first triangle", { min: 0.1, max: 1.5, step: 0.1, value: 0.6, format: (v) => v.toFixed(1) }, () => place(corners[0]));
  const chart = lineChart(root, { title: "Distance to the lowest point, and size of the triangle", x: "Steps", y: "Distance", log: true, height: 230 });

  let corners = [];
  let walk = null;

  function load() {
    map.show(land.value);
    place(PLACES[land.value].start);
  }

  /** Puts a new triangle at a place. */
  function place([x, y]) {
    corners = groups(triangleAround(x, y, size.value), 2);
    change();
  }

  function change() {
    const run = new TriangleWalk(land.value, new Float64Array(corners.flat()), MOST, SMALL);
    walk = readWalk(run);
    run.free();
    steps.setMax(walk.moves.length, 0);
    explain();
  }

  function explain() {
    map.view.dirty = true;
    if (!walk) return;
    const now = steps.step;
    const { corners: [low, second, high], asked, far } = walk.triangles[now];
    const move = walk.moves[now];
    const height = (v) => digits(v, 3).replace("-", "−");
    out.set({ low: height(low[2]), high: height(high[2]), asked, size: digits(sizeOf(walk.triangles[now]), 2), far: digits(far, 2) });
    const points = (values) => values.map((v, i) => [i, v]).filter(([, v]) => v > 1e-14);
    chart.update({
      marker: now,
      series: [
        { name: "Distance", color: "s1", points: points(walk.triangles.map((t) => t.far)) },
        { name: "Size", color: "s2", points: points(walk.triangles.map(sizeOf)) },
      ],
    });
    const plan = move ? trianglePlan(move.mirrored[2], low[2], second[2], high[2]) : -1;
    const used = [!!move, plan === 0, plan === 1, plan === 2, plan === 3, move?.kind === 4];
    lines.forEach((line, i) => (line[3] = used[i]));
    mark(true);
    if (!move) return say(far < 1e-4 ? "Arrived. The triangle is smaller than a millionth now, and it never needed a slope." : "The triangle is tiny now, so the search ends here.");
    const tried = `The mirrored corner has the height ${height(move.mirrored[2])}.`;
    say({
      mirror: move.second ? `${tried} That is the best so far, but twice as far is no better. The corner stays at the mirrored place.` : `${tried} That is not the best, but better than one of the others, so the corner stays there.`,
      stretch: `${tried} That is the best so far. Twice as far is even better, so the triangle gets longer in this direction.`,
      "half way": `${tried} It would be the highest corner again. Half of the way is better.`,
      inside: `${tried} That is no better than before, so the corner moves towards the others and stays on its side. The triangle gets smaller.`,
      shrink: `${tried} Nothing on this line helps, so all corners move halfway to the lowest one.`,
    }[MOVES[move.kind]]);
  }

  function draw() {
    map.ground();
    drawWalk(map.view, walk, steps.step);
    // The start stays visible, because its corners can be dragged.
    if (steps.step > 0) corners.forEach((corner) => map.view.dot([...corner, 0], 4, colors.ink, { lift: 3 }));
    map.view.flush();
  }

  map.drag(() => corners, (to, i) => {
    corners[i] = to;
    change();
  });
  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
