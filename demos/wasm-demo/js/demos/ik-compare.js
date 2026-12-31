// Two arms with the same start and the same target. Each follows it with its own method.

import { drawArm, turnTogether } from "../arm-parts.js";
import { ARMS, METHODS, NEAR, build, nameOf, partsOf } from "../ik-arms.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, h, legend, stage } from "../ui.js";
import { View, colors, draggable, fade } from "../view.js";
import { add } from "../math.js";

const DT = 1 / 60;
/** Steps that the chart and the table look back on: six seconds. */
const WINDOW = 360;
const DEG = 180 / Math.PI;
const SIDES = [["s1", "Blue"], ["s2", "Orange"]];
const RESULT = ["distance", "iterations", "turn", "jolt", "limits"];

/** Two methods in the address, such as ik-compare/#ccd,jacobian. */
const chosen = () => {
  const known = location.hash.slice(1).split(",").filter((id) => METHODS.some(([method]) => method === id));
  return known.length === 2 ? known : ["fabrik", "jacobian"];
};

const WAYS = {
  hold: null,
  circle: (t) => [Math.cos(t), Math.sin(t), Math.sin(t)],
  eight: (t) => [Math.sin(t), Math.sin(2 * t), Math.cos(t)],
  // Nine places, one after the other.
  jumps: (t) => {
    const k = Math.floor(t / 1.5) % 9;
    return [Math.cos(2.4 * k), Math.sin(4.1 * k + 1), Math.sin(5.3 * k)];
  },
};

const CHARTS = {
  distance: { name: "Distance to the target", of: (step) => Math.log10(Math.max(1e-5, step.distance)), range: [-5, 0.5], ticks: [-5, -4, -3, -2, -1, 0], format: (v) => ({ "-5": "0.01 mm", "-4": "0.1 mm", "-3": "1 mm", "-2": "1 cm", "-1": "10 cm", 0: "1 m" })[v] },
  iterations: { name: "Iterations", of: (step) => step.iterations, format: digits },
  turn: { name: "Speed of the fastest joint", of: (step) => (step.turn * DEG) / DT, format: (v) => `${digits(v)}°/s` },
};

export function mount(root, { WasmArmature, WasmFollower }) {
  const methods = chosen();
  const top = controls(root);
  const pickers = SIDES.map(([, name], i) => top.select(`${name} arm`, METHODS, methods[i], (id) => {
    methods[i] = id;
    history.replaceState(null, "", `#${methods}`);
    restart();
  }));
  const layout = choice(root, "Arrangement", [["side", "Side by side"], ["over", "Over each other"]], "side", () => arrange());
  const pair = root.appendChild(h("div", { class: "pair" }));
  const views = SIDES.map(([, name]) => new View(stage(pair, `The ${name.toLowerCase()} arm follows a target that you can drag`), { orbit: true, yaw: 0.5, pitch: 0.2 }));
  legend(root, [["s1", "Blue arm"], ["s2", "Orange arm"], ["s3", "Target, drag it"]]);
  const say = caption(root);

  const bar = controls(root);
  const kind = bar.select("Arm", Object.entries(ARMS).map(([id, { name }]) => [id, name]), "robot", () => rebuild());
  const way = bar.select("Target", [["circle", "Goes in a circle"], ["eight", "Goes in an eight"], ["jumps", "Jumps"], ["hold", "Stands still"]], "circle", () => (stepsLeft = 0));
  const speed = bar.slider("Speed", { min: 0.2, max: 4, step: 0.1, value: 1, format: (v) => `× ${v.toFixed(1)}` });
  const most = bar.slider("Most iterations per solve", { min: 1, max: 30, value: 20 }, () => tune());
  const limits = bar.toggle("Limit the joints", false, () => rebuild());
  bar.button("Same start again", () => restart());

  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div", { class: "scroll-x" }));
  const shown = choice(left, "Chart", Object.entries(CHARTS).map(([id, { name }]) => [id, name]), "distance", () => (dirty = true));
  const chart = new View(stage(left, "Both methods over the last six seconds", "low"), { flat: true });
  const cells = {};
  const heads = SIDES.map(([color], i) => h("th", { scope: "col", "data-value": `name-${"ab"[i]}`, style: `color: var(--${color})` }));
  const line = (id, name) => {
    cells[id] = SIDES.map((_, i) => h("td", { "data-value": `${id}-${"ab"[i]}` }, "–"));
    return h("tr", {}, h("th", { scope: "row" }, name), ...cells[id]);
  };
  right.append(h("table", { class: "compare duel" },
    h("thead", {}, h("tr", {}, h("th", {}, "Last six seconds"), ...heads)),
    h("tbody", {},
      line("mean", "Typical distance"),
      line("worst", "Largest distance"),
      line("iterations", "Iterations per solve"),
      line("time", "Time per solve"),
      line("fastest", "Fastest joint"),
      line("jolt", "Jolts of the joints"),
      line("limits", "Joints at a limit"))));

  let arm = null;
  let start = null;
  let followers = [];
  let logs = [[], []];
  let times = [0, 0];
  let target = null;
  let clock = 0;
  let wait = 0;
  let stepsLeft = 0;
  let count = 0;
  let dirty = true;

  const tip = () => arm.joints.length - 1;
  const at = () => arm.world(target);

  for (const view of views)
    draggable(view, () => [{ at: target, reach: 45, move: (p) => {
      way.value = "hold";
      target = arm.flat ? [p[0], p[1], 0] : p;
      stepsLeft = WINDOW;
    } }]);

  function arrange() {
    const over = layout.value === "over";
    views[1].canvas.hidden = over;
    views[0].canvas.classList.toggle("tall", over);
    for (const view of views) view.resize();
    dirty = true;
  }

  function rebuild() {
    if (arm !== ARMS[kind.value]) target = null;
    arm = ARMS[kind.value];
    const model = build(WasmArmature, arm, limits.checked);
    start = model.pack();
    followers.forEach((follower) => follower.free());
    followers = methods.map((method) => new WasmFollower(model, tip(), method));
    model.free();
    for (const view of views) {
      Object.assign(view, arm.view);
      view.resize();
    }
    restart();
  }

  function tune() {
    followers.forEach((follower, i) => follower.set(methods[i], most.value, NEAR));
  }

  function restart() {
    tune();
    followers.forEach((follower) => follower.place(start));
    logs = [[], []];
    times = [0, 0];
    [clock, wait, count] = [0, 0, 0];
    stepsLeft = WINDOW;
    if (WAYS[way.value]) target = onWay(0);
    else if (!target) target = arm.path[0];
    // The way from the start to the target is not part of the comparison.
    for (let i = 0; i < 20; i++) followers.forEach((follower) => follower.step(...at()));
    heads.forEach((head, i) => (head.textContent = nameOf(methods[i])));
    dirty = true;
  }

  /** Where the target is at a time. */
  function onWay(t) {
    const go = WAYS[way.value](t);
    return arm.path[0].map((middle, k) => middle + arm.path[1][k] * go[k]);
  }

  function step() {
    if (WAYS[way.value]) {
      clock += DT * speed.value;
      target = onWay(clock);
    } else if (stepsLeft-- <= 0) {
      return;
    }
    // Clocks of browsers are coarse, so the same solve runs many times. Which one goes first changes.
    if (count % 12 === 0)
      for (const i of count % 24 ? [0, 1] : [1, 0]) {
        const repeat = times[i] ? Math.max(2, Math.min(60, Math.round(0.8 / times[i]))) : 10;
        const from = performance.now();
        followers[i].rehearse(...at(), repeat);
        const spent = (performance.now() - from) / repeat;
        times[i] += (spent - times[i]) * (times[i] ? 0.12 : 1);
      }
    count++;
    followers.forEach((follower, i) => {
      const values = follower.step(...at());
      logs[i].push(Object.fromEntries(RESULT.map((name, k) => [name, values[k]])));
      if (logs[i].length > WINDOW) logs[i].shift();
    });
    dirty = true;
  }

  const mean = (list, of) => list.reduce((sum, item) => sum + of(item), 0) / list.length;
  const size = (meters) => (meters < 1e-3 ? `${digits(1000 * meters, 2)} mm` : meters < 0.1 ? `${digits(1000 * meters, 3)} mm` : `${digits(meters, 3)} m`);

  function write() {
    if (!logs[0].length) return;
    const both = logs.map((list, i) => ({
      mean: mean(list, (s) => s.distance),
      worst: Math.max(...list.map((s) => s.distance)),
      iterations: mean(list, (s) => s.iterations),
      time: times[i],
      fastest: (Math.max(...list.map((s) => s.turn)) * DEG) / DT,
      jolt: mean(list, (s) => s.jolt) * DEG,
      limits: list.at(-1).limits,
    }));
    const words = {
      mean: size, worst: size, iterations: (v) => v.toFixed(1), time: (v) => `${digits(1000 * v, 2)} µs`,
      fastest: (v) => `${digits(v, 3)}°/s`, jolt: (v) => `${digits(v, 2)}°`, limits: String,
    };
    for (const [id, row] of Object.entries(cells)) {
      const values = both.map((b) => b[id]);
      row.forEach((cell, i) => {
        const text = words[id](values[i]);
        if (cell.textContent !== text) cell.textContent = text;
        // Below 1 mm both have arrived, and a small difference says nothing.
        const same = id === "mean" || id === "worst" ? Math.max(...values) <= NEAR : false;
        cell.classList.toggle("best", !same && values[i] < 0.95 * values[1 - i]);
      });
    }
    const names = methods.map(nameOf);
    const late = both.map((b) => b.mean > 5 * NEAR);
    const place = (worst) => (worst <= 2 * NEAR ? "at the target" : `within ${size(worst)} of the target`);
    const together = `Both stay ${place(Math.max(both[0].worst, both[1].worst))}`;
    if (methods[0] === methods[1]) say("Both arms use the same method, so they do exactly the same. Pick another one for one of them.");
    else if (late[0] !== late[1]) say(`${names[late[0] ? 1 : 0]} stays ${place(both[late[0] ? 1 : 0].worst)}. ${names[late[0] ? 0 : 1]} does not: it gets stuck, or runs out of iterations.`);
    else if (late[0]) say("Neither of them stays at the target. It may be out of reach, or they need more iterations.");
    else {
      const calm = both[0].jolt < both[1].jolt ? 0 : 1;
      const ratio = both[1 - calm].jolt / both[calm].jolt;
      say(ratio > 1.3
        ? `${together}. The joints of ${names[calm]} move more evenly: the jolts of ${names[1 - calm]} are ${digits(ratio, 2)} times as large.`
        : `${together}, and the joints of both move about equally evenly.`);
    }
  }

  function drawChart() {
    const { of, range, ticks, format, name } = CHARTS[shown.value];
    const lines = logs.map((list) => list.map((step, i) => [(i - list.length) * DT, of(step)]));
    const top = Math.max(1e-6, ...lines.flat().map(([, y]) => y));
    chart.clear();
    const plot = new Plot(chart, { x: [-WINDOW * DT, 0], y: range ?? [0, 1.1 * top], box: [66, 26, -14, -38] });
    plot.axes({ x: "Seconds ago", y: name, ys: ticks, formatX: (v) => digits(Math.abs(v)), formatY: format });
    plot.clip(() => {
      plot.line(lines[1], colors.s2, 2.2);
      plot.line(lines[0], colors.s1, 2.2);
    });
  }

  function drawWay(view) {
    if (!WAYS[way.value] || way.value === "jumps") return;
    const points = Array.from({ length: 73 }, (_, i) => onWay((2 * Math.PI * i) / 72));
    view.path(points, fade(colors.s3, 0.7), 1.5, { dash: [4, 6], lift: -3 });
  }

  function draw() {
    const over = layout.value === "over";
    const parts = followers.map((follower) => partsOf(follower, arm));
    const paint = [colors.s1, colors.s2];
    views.forEach((view, i) => {
      if (over && i) return;
      view.clear();
      if (!arm.flat) view.floor(3);
      drawWay(view);
      if (over) parts.forEach((part, k) => drawArm(view, part, paint[k], { size: arm.size, alpha: 0.62 }));
      else {
        drawArm(view, parts[1 - i], paint[1 - i], { size: arm.size, alpha: 0.16, lift: -4 });
        drawArm(view, parts[i], paint[i], { size: arm.size });
      }
      parts.forEach((part, k) => (over || k === i) && view.dot(part.places.at(-1), 6, paint[k], { lift: 7 }));
      view.dot(target, 9, colors.s3, { lift: 6 });
      if (!over) view.text(add(view.fromView([-view.width / 2 / view.scale, view.height / 2 / view.scale, 0]), view.target), nameOf(methods[i]), { dx: 14, dy: 26, color: paint[i] });
      view.flush();
    });
  }

  addEventListener("hashchange", () => {
    chosen().forEach((id, i) => {
      methods[i] = id;
      pickers[i].value = id;
    });
    restart();
  });

  rebuild();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait = Math.min(wait + dt, 3 * DT);
      while (wait >= DT) {
        wait -= DT;
        step();
      }
      if (turnTogether(views)) dirty = true;
      if (!dirty && !views.some((view) => view.dirty) && !chart.dirty) return;
      draw();
      drawChart();
      write();
      dirty = false;
      for (const view of [...views, chart]) view.dirty = false;
    },
  };
}
