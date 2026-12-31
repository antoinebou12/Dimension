// A heavy ball on a light chain, with the joints solved one after the other and all together.

import { View, WorldPainter, colors, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { Stopwatch, caption, controls, digits, h, readouts, stage } from "../ui.js";

const STEP = 1 / 60;
const SECONDS = 10;
const LINK = 0.2;
const RADIUS = 0.34;
const LEAN = 0.9;
const LANES = [
  { id: "pgs", name: "One by one", color: "s2" },
  { id: "direct", name: "All at once", color: "s1" },
];

function build(wasm, solver, links, load) {
  const world = new wasm.PhysicsWorld();
  const way = [Math.sin(-LEAN), -Math.cos(LEAN), 0];
  const at = (d) => [way[0] * d, way[1] * d, 0];
  const turn = [Math.cos(LEAN / 2), 0, 0, -Math.sin(LEAN / 2)];
  let last = world.addBox([0, 0, 0], [0.12, 0.06, 0.12], 0);
  for (let k = 0; k < links; k++) {
    const link = world.addBox(at((k + 0.5) * LINK), [0.035, 0.42 * LINK, 0.035], 0.3);
    world.setOrientation(link, turn);
    world.addBallJoint(last, link, at(k * LINK));
    last = link;
  }
  const ball = world.addSphere(at(links * LINK + RADIUS), RADIUS, load);
  world.addBallJoint(last, ball, at(links * LINK));
  world.jointSolver = solver;
  world.setSleeping(false);
  return { world, ball, length: links * LINK + RADIUS };
}

export function mount(root, wasm) {
  const row = h("div", { class: "pair" });
  root.append(row);
  const lanes = LANES.map((lane) => {
    const cell = h("div", {}, h("h3", {}, h("i", { class: "key", style: `background: var(--${lane.color})` }), lane.name));
    row.append(cell);
    return {
      ...lane,
      view: new View(stage(cell, `The chain, solved ${lane.name.toLowerCase()}`, "low"), { yaw: 0.3, pitch: 0.12 }),
      numbers: readouts(cell, { stretch: "Longer by", time: "Time per step" }),
      watch: new Stopwatch(),
    };
  });
  const say = caption(root);
  const bar = controls(root);
  const load = bar.slider("Ball", { min: 0, max: 2.2, step: 0.1, value: 1.8, format: (v) => `${digits(10 ** v, 2)} kg` }, () => rebuild());
  const links = bar.slider("Links", { min: 2, max: 40, value: 12 }, () => rebuild());
  bar.button("Start again", () => rebuild());
  const place = h("div");
  root.append(place);
  let chart, time, owed;

  function rebuild() {
    [time, owed] = [0, 0];
    for (const lane of lanes) {
      lane.world?.free();
      Object.assign(lane, build(wasm, lane.id, links.value, 10 ** load.value), { points: [[0, 0]], worst: 0 });
      lane.watch.value = 0;
      lane.painter = new WorldPainter(lane.world, { colorOf: (i) => (i === 0 ? colors.shape : i % 2 ? colors[lane.color] : mix(colors[lane.color], colors.stage, 0.3)) });
    }
    place.replaceChildren();
    chart = lineChart(place, { title: "How much longer the chain got", x: "Seconds", y: "Share (%)", height: 220 });
    say(`The links weigh 0.3 kg each. The ball is ${digits(10 ** load.value / 0.3, 2)} times as heavy as one of them.`);
    show();
  }

  /** When a chain gets too long for its picture, both views zoom out. */
  function zoom() {
    const room = Math.max(...lanes.map((lane) => lane.length * (1 + lane.worst / 100)));
    for (const { view } of lanes) {
      Object.assign(view, { target: [0, -0.62 * room, 0], fit: [1.05 * room, 0.78 * room] });
      view.resize();
    }
  }

  function step() {
    time += STEP;
    for (const lane of lanes) {
      lane.watch.run(() => lane.world.step(STEP));
      const [x, y, z] = lane.world.transforms().subarray(7 * lane.ball, 7 * lane.ball + 3);
      const longer = 100 * Math.max(0, Math.hypot(x, y, z) / lane.length - 1);
      lane.worst = Math.max(lane.worst, longer);
      if (time <= SECONDS && time - lane.points.at(-1)[0] >= 0.1 - 1e-6) lane.points.push([Number(time.toFixed(2)), longer]);
    }
  }

  function show() {
    zoom();
    for (const lane of lanes) lane.numbers.set({ stretch: `${digits(lane.worst, 2)} %`, time: lane.watch.value ? `${digits(lane.watch.value, 2)} ms` : "–" });
    chart.update({ series: lanes.map((l) => ({ name: l.name, color: l.color, points: l.points })) });
  }

  function draw() {
    for (const { view, painter } of lanes) {
      view.clear();
      painter.draw(view, { sleeping: false });
      view.flush();
    }
  }

  rebuild();
  let shown = 0;
  return {
    redraw: () => (show(), draw()),
    frame(dt) {
      owed = Math.min(owed + dt, 4 * STEP);
      for (; owed >= STEP; owed -= STEP) step();
      if (Math.abs(time - shown) >= 0.1) {
        shown = time;
        show();
      }
      draw();
    },
  };
}
