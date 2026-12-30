// Two prizes, and a share of random steps. One robot on the map, and 100 of them for each share in the chart.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { Queue, stroke } from "../flat.js";
import { beside, drawAgent, drawCells, groundOf, layout } from "../reward-map.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const PICTURE = "........\n........\ng..S...G";
const [COLUMNS, ROWS] = [8, 3];
const [RATE, DISCOUNT] = [0.5, 0.9];
/** Steps to the large prize on the best way. */
const BEST = 4;
const [EPISODES, SHOWN] = [1000, 30];
/** Shares of random steps in the chart, and the robots for each one, in groups. */
const [SHARES, GROUPS, ROBOTS] = [11, 5, 20];

export function mount(root, { RewardWalk, explorers }) {
  const pair = h("div", { class: "pair" });
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  root.append(pair);
  left.append(h("h3", {}, "One robot, its last 30 episodes"));
  const view = new View(stage(left, "A world with a small prize on the left and a large one on the right. Lines show where the robot walked", "q-explore"), { flat: true });
  right.append(h("h3", {}, "100 robots for each share of random steps"));
  const chart = new View(stage(right, "Two curves over the share of random steps: how many robots know the best way, and how much they earn while they learn", "q-explore"), { flat: true });
  legend(right, [["s1", "Know the best way"], ["s2", "Earned while learning"]]);
  const say = caption(root);
  const bar = controls(root);
  const random = bar.slider("Random steps", { min: 0, max: 100, step: 10, value: 0, format: (v) => `${v}%` }, () => learn());
  bar.button("Another robot", () => {
    seed++;
    learn();
  });
  const out = readouts(root, { prize: "This robot has learned the way to", knows: "Robots that know the best way", earned: "Earned while learning, of the best" });

  const cells = groundOf(PICTURE);
  const start = PICTURE.replaceAll("\n", "").indexOf("S");
  const queue = new Queue(6);
  const shares = Array.from({ length: SHARES }, () => ({ count: 0, knows: 0, earned: 0 }));
  /** The first robots find the small prize, others the large one. */
  let seed = 2;
  let values = [];
  let trips = [];
  let prize = null;
  /** Whether its way to the large prize is longer than it has to be. */
  let detour = false;
  let dirty = true;

  function learn() {
    const world = new RewardWalk(PICTURE, seed);
    const share = random.value / 100;
    world.practice(EPISODES - SHOWN, RATE, DISCOUNT, share, 0);
    trips = [[]];
    for (const cell of world.trips(SHOWN, RATE, DISCOUNT, share)) {
      if (cell >= 0) trips.at(-1).push(cell);
      else {
        trips.at(-1).push(beside(trips.at(-1).at(-1), -1 - cell, COLUMNS));
        trips.push([]);
      }
    }
    trips.pop();
    values = Array.from(world.values());
    const way = Array.from(world.bestWay(Float64Array.from(values)));
    const arrives = way.pop() === 1;
    const last = way.at(-1);
    const four = values.slice(4 * last, 4 * last + 4);
    prize = arrives ? cells[beside(last, four.indexOf(Math.max(...four)), COLUMNS)] : null;
    detour = prize === "G" && way.length > BEST;
    world.free();
    dirty = true;
  }

  function drawMap() {
    const at = layout(view, COLUMNS, ROWS);
    const c = view.context;
    view.clear();
    // Every episode is a line of its own, a little beside the others.
    const under = () => trips.forEach((trip, i) => {
      const [dx, dy] = [0.3 * at.side * Math.sin(2.4 * i), 0.3 * at.side * Math.cos(3.9 * i)];
      stroke(c, trip.map(at.middle).map(([x, y]) => [x + dx, y + dy]), fade(colors.s1, 0.35), 1.5);
    });
    drawCells(c, at, cells, values, { numbers: false, fill: false, here: start, under });
    drawAgent(c, at.middle(start), 0.8 * at.side, { way: prize === "g" ? 3 : 1 });
  }

  const plotOf = () => new Plot(chart, { x: [0, 100], y: [0, 100], box: [44, 16, -24, -40] });
  draggable(chart, () => [plotOf().handle([random.value, 50], (x) => {
    const next = 10 * Math.round(Math.max(0, Math.min(100, x)) / 10);
    if (next === random.value) return;
    random.value = next;
    learn();
  }, 400)]);

  function drawChart() {
    const plot = plotOf();
    chart.clear();
    plot.axes({ x: "Random steps", xs: [0, 20, 40, 60, 80, 100], ys: [0, 25, 50, 75, 100], formatX: (v) => `${v}%`, formatY: (v) => `${v}%` });
    plot.line([[random.value, 0], [random.value, 100]], fade(colors.ink, 0.45), 1.5);
    for (const [name, color] of [["knows", colors.s1], ["earned", colors.s2]]) {
      const points = shares.map((share, i) => [10 * i, share]).filter(([, share]) => share.count).map(([x, share]) => [x, (100 * share[name]) / share.count]);
      if (points.length > 1) plot.line(points, color, 2.5);
      for (const point of points) plot.dot(point, point[0] === random.value ? 7 : 3.5, color);
    }
  }

  function draw() {
    drawMap();
    drawChart();
    const share = shares[random.value / 10];
    const percent = (part) => (share.count ? `${Math.round((100 * part) / share.count)}%` : "…");
    out.set({ prize: detour ? "a detour" : { G: "the large prize", g: "the small prize" }[prize] ?? "no prize", knows: percent(share.knows), earned: percent(share.earned) });
    if (!random.value && detour) say("This robot found the large prize, but on a detour. It never tries anything else, so it will never notice.");
    else if (!random.value) say(prize === "g" ? "It found the small prize first, and has gone there ever since. Nothing tells it that there is a larger one." : "This robot was lucky and found a short way to the large prize first. Try another robot.");
    else if (detour) say(`With ${random.value}% random steps, this robot found the large prize, but it still makes a detour. More practice would help.`);
    else if (random.value === 100) say("It knows the best way, look at the arrows. But it never uses them, and stumbles around forever.");
    else if (prize === "g") say(`Even with ${random.value}% random steps, this robot still prefers the small prize. More practice or more random steps would help.`);
    else if (random.value > 60) say("It knows the way to the large prize, but most of its steps are random, so it rarely gets there straight.");
    else say("Now and then, a random step led it further to the right, until it found the large prize. Most of the time it uses what it knows.");
  }

  queue.start(SHARES * GROUPS, (i) => {
    const [group, share] = [Math.floor(i / SHARES), i % SHARES];
    const [knows, earned] = explorers(PICTURE, 1 + group * ROBOTS, ROBOTS, EPISODES, RATE, DISCOUNT, share / 10);
    shares[share].count++;
    shares[share].knows += knows;
    shares[share].earned += earned;
  });
  learn();
  return {
    redraw: () => (dirty = true),
    frame() {
      const worked = queue.run();
      root.dataset.done = queue.done;
      if (worked || dirty || view.dirty || chart.dirty) draw();
      dirty = view.dirty = chart.dirty = false;
    },
  };
}
