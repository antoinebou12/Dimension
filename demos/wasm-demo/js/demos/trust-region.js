// A trust region step by step: the bowl, the circle around the place, and the check of each step.

import { colors, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { PLACES, SearchMap, placeOptions, signed } from "../search-map.js";
import { barChart, lineChart } from "../chart.js";
import { algorithm, caption, choice, controls, digits, h, legend, player, readouts } from "../ui.js";

const MOST = 200;
/** Height lines of the bowl. */
const LEVELS = 9;
/** The bowl in 3D. */
const [RINGS, SPOKES] = [8, 41];
/** Why a step ends where it ends, as in the binding. */
const [JUMP, SLOPE, BEND, PASS] = [0, 1, 2, 3];
const LINES = [
  [0, "make a bowl from slope and curvature"],
  [0, "find its lowest place *in the circle*"],
  [0, "ratio = real gain / promised gain"],
  [0, "*if* ratio < ¼: make the circle small", "The bowl was wrong"],
  [0, "*if* ratio > ¾: double the circle", "The bowl was right, and the circle was in the way"],
  [0, "*if* ratio > 0.1: go there", "Otherwise stay and try again"],
];

export function mount(root, wasm) {
  const { TrustWalk, NewtonWalk } = wasm;
  const land = choice(root, "Landscape", placeOptions("banana", "rosenbrock", "hills", "four", "pass"), "banana", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));

  const map = new SearchMap(left, wasm, "A landscape with a circle around the present place, and the way of the search");
  legend(left, [["s2", "The circle, and the bowl inside of it"], ["s3", "Step to the lowest place that was found in it"], ["ink", "Way so far"]]);
  const say = caption(left);
  const steps = player(left, { label: "Try", interval: 1.1, onChange: () => explain() });

  const lines = LINES.map((line) => [...line]);
  const mark = algorithm(side, lines);
  const gains = barChart(side, { title: "How far down does this step go?" });
  const out = readouts(side, { ratio: "Real gain / promised gain", radius: "Radius of the circle", far: "Distance to the lowest point" });

  const row = controls(root);
  const slider = (name) => row.slider(name, { min: -5, max: 5, step: 0.05, value: 0, format: signed(2) }, () => change());
  const [startX, startY] = [slider("Start, left to right"), slider("Start, down to up")];
  const radius = row.slider("First radius", { min: 0.1, max: 2, step: 0.1, value: 0.5, format: (v) => v.toFixed(1) }, () => change());
  const plain = row.toggle("Compare with Newton's method without a circle", false, () => explain());
  const chart = lineChart(root, { title: "Distance to the lowest point after each try", x: "Tries", y: "Distance", log: true, height: 230 });

  let walk = null;
  let visits = [];
  let newton = [];
  let bowls = new Map();

  function load() {
    map.show(land.value);
    const [x0, y0, x1, y1] = map.relief.area;
    [startX.input.min, startX.input.max, startY.input.min, startY.input.max] = [x0, x1, y0, y1].map((v) => v.toFixed(1));
    [startX.value, startY.value] = PLACES[land.value].start;
    change();
  }

  function change() {
    walk?.free();
    bowls = new Map();
    walk = new TrustWalk(land.value, startX.value, startY.value, radius.value, MOST);
    visits = groups(walk.visits(), 12).map(([x, y, height, far, r, dx, dy, end, promised, real, ratio, taken]) =>
      ({ place: [x, y], height, far, radius: r, step: [dx, dy], end, promised, real, ratio, taken: taken === 1 }));
    const other = new NewtonWalk(land.value, "newton", startX.value, startY.value, 60);
    newton = groups(other.visits(), 8).map(([x, y]) => [x, y]);
    other.free();
    // A walk that flies off would squeeze everything else in the chart.
    const lost = newton.findIndex((place) => map.distance(place) > 20);
    if (lost >= 0) newton.length = lost;
    steps.setMax(visits.length - 1, 0);
    explain();
  }

  function drawChart() {
    const points = (values) => values.map((v, i) => [i, v]).filter(([, v]) => v > 1e-14);
    const series = [
      { name: "Distance", color: "s3", points: points(visits.map((v) => v.far)) },
      { name: "Radius", color: "s2", points: points(visits.slice(0, -1).map((v) => v.radius)) },
      { name: "Plain Newton", quiet: true, points: points(newton.slice(0, visits.length + 8).map((place) => map.distance(place))) },
    ];
    chart.update({ marker: steps.step, series: plain.checked ? series : series.slice(0, 2) });
  }

  function explain() {
    map.view.dirty = true;
    if (!visits.length) return;
    const v = visits[steps.step];
    const last = steps.step === visits.length - 1;
    const poor = !last && v.ratio < 0.25;
    const good = !last && v.ratio > 0.75 && v.end !== JUMP;
    const used = [true, true, true, poor, good, v.taken];
    lines.forEach((line, i) => (line[3] = !last && used[i]));
    mark(true);
    gains.update([
      { name: "Promised", value: v.promised, color: "s2" },
      { name: "Real", value: v.real, color: v.taken ? "s3" : "bad" },
    ]);
    out.set({ ratio: last ? "–" : digits(v.ratio, 2).replace("-", "−"), radius: last ? "–" : digits(v.radius), far: digits(v.far, 2) });
    drawChart();
    if (last) return say(v.far < 1e-3 ? "Arrived. The lowest place of the bowl is right here." : "The search stopped here.");
    const how = {
      [JUMP]: "The whole jump of Newton's method fits into the circle.",
      [SLOPE]: "The circle is small, so the step goes straight downhill until its edge.",
      [BEND]: "The path starts straight downhill, bends towards Newton's jump, and stops at the circle.",
      [PASS]: "This bowl does not open to the top, so Newton's jump is useless here. In the circle, it still has a lowest place on the edge.",
    }[v.end];
    const what = !v.taken ? "But the real ground is hardly lower there, or even higher. The search stays and takes a smaller circle."
      : poor ? "It went down, but much less than promised, so the circle shrinks."
      : good ? "The promise was right, so the next circle is twice as large."
      : "The circle keeps its size.";
    say(`${how} ${what}`);
  }

  function drawCircle(now, { place, radius: r }) {
    const { view } = map;
    if (view.solid) {
      map.relief.sheet(walk.sheet(now, RINGS, SPOKES), RINGS, colors.s2, { lift: 3 });
      view.circle(place, r, { stroke: colors.s2, lift: 1 });
      return;
    }
    if (!bowls.has(now)) bowls.set(now, groups(walk.bowlLines(now, LEVELS), 4));
    const [x, y, , scale] = view.project([...place, 0]);
    const pixels = bowls.get(now).map(([a, b, c, d]) => [...view.project([a, b, 0]).slice(0, 2), ...view.project([c, d, 0]).slice(0, 2)]);
    view.push(1, (c) => {
      c.save();
      c.beginPath();
      c.arc(x, y, r * scale, 0, 7);
      c.fillStyle = fade(colors.s2, 0.1);
      c.fill();
      c.clip();
      c.beginPath();
      for (const [a, b, d, e] of pixels) {
        c.moveTo(a, b);
        c.lineTo(d, e);
      }
      c.strokeStyle = fade(colors.s2, 0.6);
      c.lineWidth = 1.3;
      c.stroke();
      c.restore();
      c.beginPath();
      c.arc(x, y, r * scale, 0, 7);
      c.strokeStyle = colors.s2;
      c.lineWidth = 2.5;
      c.stroke();
    });
  }

  function drawStep(now, { place, step, end, taken }) {
    const { view } = map;
    const goal = place.map((p, i) => p + step[i]);
    const corner = walk.corner(now);
    const color = taken ? colors.s3 : colors.bad;
    if (end === BEND && corner.length) {
      const bend = place.map((p, i) => p + corner[i]);
      strokePath(view, [place, bend], color, 3.5, { lift: 6 });
      view.arrow([...bend, 0], [goal[0] - bend[0], goal[1] - bend[1], 0], color, 3.5, 6);
    } else {
      view.arrow([...place, 0], [...step, 0], color, 3.5, 6);
    }
    if (!taken) view.text([...goal, 0], "not taken", { dx: 9, dy: 5, color });
  }

  function draw() {
    const { view } = map;
    map.ground();
    const now = steps.step;
    if (plain.checked) {
      strokePath(view, newton, colors.muted, 2, { lift: 2, dash: [2, 6] });
      newton.forEach((place) => view.dot([...place, 0], 3.5, colors.muted, { lift: 2 }));
    }
    map.way(visits.map(({ place }) => place), now);
    if (now < visits.length - 1) {
      drawCircle(now, visits[now]);
      drawStep(now, visits[now]);
    }
    if (now > 0) view.dot([...visits[0].place, 0], 5, colors.ink, { lift: 8 });
    view.dot([...visits[now].place, 0], 7, colors.ink, { lift: 9 });
    view.flush();
  }

  map.drag(() => [[startX.value, startY.value]], (to) => {
    [startX.value, startY.value] = to;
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
