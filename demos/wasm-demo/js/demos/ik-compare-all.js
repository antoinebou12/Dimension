// All methods get the same targets, always from the same start.

import { drawArm } from "../arm-parts.js";
import { ARMS, METHODS, NEAR, build, nameOf, partsOf } from "../ik-arms.js";
import { caption, controls, digits, h, legend, stage } from "../ui.js";
import { length, sub } from "../math.js";
import { View, colors, mix } from "../view.js";

const TARGETS = 200;
const DEG = 180 / Math.PI;
/** Milliseconds of work per frame. */
const BUDGET = 6;

const COLUMNS = {
  arrived: { name: "Arrived", about: "within 1 mm", more: true, of: (r) => r.arrived / r.tried, top: 1, format: (v) => `${Math.round(100 * v)}%` },
  iterations: { name: "Iterations", about: "typical", of: (r) => middle(r.iterations), format: digits },
  time: { name: "Time", about: "typical", of: (r) => evened(r.times), format: (v) => `${digits(1000 * v, 2)} µs` },
  turn: { name: "Turn", about: "of the joint that turns most", of: (r) => middle(r.turns), format: (v) => `${digits(v, 2)}°` },
};

/**
 * The mean without the largest and the smallest values. The clock of a browser moves in steps, and
 * the median would only pick one of them.
 */
function evened(list) {
  const cut = Math.floor(list.length / 20);
  const kept = [...list].sort((a, b) => a - b).slice(cut, list.length - cut);
  return kept.reduce((sum, v) => sum + v, 0) / kept.length;
}

function middle(list) {
  const sorted = [...list].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)] ?? 0;
}

export function mount(root, { WasmArmature, WasmFollower }) {
  const bar = controls(root);
  const kind = bar.select("Arm", Object.entries(ARMS).map(([id, { name }]) => [id, name]), "robot", () => begin());
  const most = bar.slider("Most iterations", { min: 5, max: 100, step: 5, value: 30 }, () => begin());
  const limits = bar.toggle("Limit the joints", false, () => begin());
  bar.button("Other targets", () => {
    seed += 1;
    begin();
  });
  const side = root.appendChild(h("div", { class: "main-side" }));
  const scroll = side.appendChild(h("div", { class: "scroll-x" }));
  const picture = side.appendChild(h("div"));
  const view = new View(stage(picture, "The start pose of the arm and all targets"), { yaw: 0.5, pitch: 0.2, orbit: true });
  legend(picture, [["s3", "Arrived"], ["bad", "Not arrived"], ["line", "Not tried yet"]]);
  const cells = new Map(METHODS.map(([id]) => [id, Object.fromEntries(Object.keys(COLUMNS).map((column) => {
    const text = h("span", { "data-value": `${column}-${id}` }, "–");
    const size = h("i");
    return [column, { text, size, cell: h("td", {}, text, size) }];
  }))]));
  const picks = new Map(METHODS.map(([id, name]) => [id, h("button", { type: "button", title: `Show where ${name} arrives`, onclick: () => choose(id) }, name)]));
  scroll.append(h("table", { class: "compare race" },
    h("thead", {}, h("tr", {}, h("th", {}, "Method"), ...Object.values(COLUMNS).map(({ name, about }) => h("th", { scope: "col" }, name, h("small", {}, about))))),
    h("tbody", {}, ...METHODS.map(([id]) => h("tr", {}, h("th", { scope: "row" }, picks.get(id)), ...Object.values(cells.get(id)).map(({ cell }) => cell))))));
  const say = caption(root);

  let seed = 1;
  let start = [];
  let targets = [];
  let runs = [];
  let turn = 0;
  let shown = "ccd";
  let dirty = true;

  function choose(id) {
    shown = id;
    for (const [other, button] of picks) button.setAttribute("aria-pressed", other === id);
    write();
  }

  function begin() {
    for (const run of runs) run.follower.free();
    const arm = ARMS[kind.value];
    const model = build(WasmArmature, arm, limits.checked);
    start = model.pack();
    let state = seed * 7919;
    const random = () => (state = (state * 48271) % 2147483647) / 2147483647;
    // The tip of a random pose is a point that the arm can reach for certain.
    targets = Array.from({ length: TARGETS }, () => {
      model.unpack(arm.joints.map((joint) => (2 * random() - 1) * (limits.checked ? 0.95 * joint[3] : 1.8)));
      model.updateKinematics();
      return model.getEndEffectorPosition(arm.joints.length - 1);
    });
    model.unpack(start);
    model.updateKinematics();
    runs = METHODS.map(([id]) => {
      const follower = new WasmFollower(model, arm.joints.length - 1, id);
      follower.set(id, most.value, NEAR);
      // The browser translates the code again after a while, and that would count for the first ones.
      follower.rehearse(...targets[0], 20);
      return { id, follower, tried: 0, arrived: 0, iterations: [], times: [], turns: [], hits: [] };
    });
    model.free();
    // All targets fit into the picture from every side.
    const center = arm.flat ? [0, 0, 0] : [0, 0.8, 0];
    const far = 1.08 * Math.max(...targets.map((target) => length(sub(arm.show(target), center))));
    Object.assign(view, arm.view, { target: center, fit: [far, far] });
    view.resize();
    turn = 0;
    write();
  }

  /** Solves one target with one method. */
  function solve(run) {
    const target = targets[run.tried++];
    run.follower.place(start);
    const from = performance.now();
    run.follower.rehearse(...target, 8);
    run.times.push((performance.now() - from) / 8);
    const [distance, iterations, turned] = run.follower.step(...target);
    const hit = distance <= 1.01 * NEAR;
    run.arrived += hit;
    run.hits.push(hit);
    run.iterations.push(iterations);
    run.turns.push(turned * DEG);
  }

  function write() {
    for (const [name, { of, format, top, more }] of Object.entries(COLUMNS)) {
      const values = runs.map((run) => (run.tried ? of(run) : NaN));
      const known = values.filter(Number.isFinite);
      const largest = top ?? Math.max(1e-9, ...known);
      const best = more ? Math.max(...known) : Math.min(...known);
      runs.forEach(({ id }, i) => {
        const { text, size, cell } = cells.get(id)[name];
        text.textContent = Number.isFinite(values[i]) ? format(values[i]) : "–";
        size.style.width = `${Number.isFinite(values[i]) ? Math.max(1, (100 * values[i]) / largest) : 0}%`;
        cell.classList.toggle("best", format(values[i]) === format(best));
      });
    }
    const done = runs[0].tried;
    const { arrived } = runs.find((run) => run.id === shown);
    say(done < TARGETS
      ? `${done} of ${TARGETS} targets. Each method starts from the same pose every time.`
      : `The arm can reach all ${TARGETS} targets. ${nameOf(shown)} got to ${arrived === TARGETS ? "all" : arrived} of them. ${arrived < TARGETS ? "Where it did not, it ran out of iterations or into a dead end. " : ""}Click another method to see its targets.`);
    dirty = true;
  }

  function draw() {
    const arm = ARMS[kind.value];
    const run = runs.find(({ id }) => id === shown);
    view.clear();
    if (!arm.flat) view.floor(3);
    run.follower.place(start);
    drawArm(view, partsOf(run.follower, arm), mix(colors.shape, colors.ink, 0.15), { size: arm.size });
    targets.forEach((target, i) => {
      const hit = run.hits[i];
      view.dot(arm.show(target), hit === false ? 5 : 3.5, hit === undefined ? colors.line : hit ? colors.s3 : colors.bad, { ring: hit === false });
    });
    view.flush();
  }

  begin();
  choose(shown);

  function work() {
    const end = performance.now() + BUDGET;
    while (performance.now() < end && runs.at(-1).tried < TARGETS) {
      solve(runs[turn]);
      turn = (turn + 1) % runs.length;
    }
    write();
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (runs.at(-1).tried < TARGETS) work();
      if (!dirty && !view.dirty) return;
      draw();
      dirty = view.dirty = false;
    },
  };
}
