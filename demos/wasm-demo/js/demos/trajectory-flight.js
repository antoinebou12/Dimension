// The shortest effort for a drone among round obstacles, one round after the other.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups, stroke } from "../flat.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";

const BEAT = 0.1;
const ENOUGH = 1e-4;
const REACH = [5, 3];
const CIRCLES = [[-1.6, 0.5, 1.1], [1.1, -1.1, 0.95], [1.5, 1.7, 0.75], [-1.2, -2.1, 0.6]];

export function mount(root, { FlightPlan }) {
  const canvas = stage(root, "A drone seen from above, with a start, a goal and four round obstacles. Drag them", "photo");
  legend(root, [["s1", "The plan"], ["muted", "First guess and earlier results"], ["s2", "Prices of the obstacles, as a push"]]);
  const say = caption(root);
  const bar = controls(root);
  const auto = bar.toggle("Rounds run by themselves", true);
  bar.button("One round", () => {
    auto.checked = false;
    round();
  });
  bar.button("From the first guess again", () => begin());
  const bend = bar.slider("Bend of the first guess", { min: -4, max: 4, step: 0.5, value: 1, format: (v) => (v ? `${Math.abs(v).toFixed(1)} m ${v > 0 ? "up" : "down"}` : "straight") }, () => begin());
  const fastest = bar.slider("Largest speed", { min: 1, max: 5, step: 0.1, value: 2.2, format: (v) => `${v.toFixed(1)} m/s` }, () => change());
  const strongest = bar.slider("Largest acceleration", { min: 0.5, max: 6, step: 0.1, value: 2, format: (v) => `${v.toFixed(1)} m/s²` }, () => change());
  const time = bar.slider("Time", { min: 4, max: 12, step: 0.5, value: 6, format: (v) => `${v.toFixed(1)} s` }, () => begin());
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const lower = new View(stage(left, "Speed and acceleration over time, with their limits", "low"), { flat: true });
  const out = readouts(side, { rounds: "Rounds", cost: "Effort", broken: "Worst broken limit", raised: "Prices went up", best: "Best effort so far in this world" });

  const view = new View(canvas, { flat: true, fit: REACH });
  const circles = CIRCLES.map((circle) => [...circle]);
  const ends = [[-4.3, 0.1], [4.3, 0.2]];
  let plan = null;
  let guess = [];
  let results = [];
  let count = 0;
  let raised = 0;
  let last = null;
  let done = false;
  let clock = 0;
  let wait = 0;
  let dirty = true;

  const flat = () => [Float64Array.from(circles.flat()), Float64Array.from(ends.flat())];
  const path = () => groups(plan.states(), 4);

  /** Starts with a smooth curve that ignores the obstacles. */
  function begin() {
    plan?.free();
    plan = new FlightPlan(...flat(), strongest.value, fastest.value, time.value, bend.value);
    guess = path();
    reset();
  }

  /** Keeps the plan while the world changes. */
  function change() {
    plan.change(...flat(), strongest.value, fastest.value);
    results = [];
    guess = [];
    reset();
  }

  function reset() {
    [count, raised, last, done, clock] = [0, 0, null, false, 0];
    dirty = true;
  }

  function round() {
    if (done) return;
    const [cost, broken, part, up] = plan.round();
    last = { cost, broken, part };
    count++;
    raised += up;
    done = (up === 1 && broken <= ENOUGH) || count >= 400;
    if (done && broken <= ENOUGH) {
      const states = path();
      // The same valley gives the same effort, and one line for it is enough.
      if (!results.some((result) => Math.abs(result.cost - cost) < 0.01 * cost)) results.push({ cost, states });
    }
    dirty = true;
  }

  draggable(view, () => [
    ...ends.map((end) => ({ at: [...end, 0], reach: 30, move: ([x, y]) => drag(end, x, y) })),
    ...circles.map((circle) => ({ at: [circle[0], circle[1], 0], reach: 0.9 * circle[2] * view.scale, move: ([x, y]) => drag(circle, x, y) })),
  ]);
  function drag(thing, x, y) {
    const inside = (v, most) => Math.max(-most, Math.min(most, v));
    thing[0] = inside(x, REACH[0] - 0.3);
    thing[1] = inside(y, REACH[1] - 0.3);
    change();
  }

  const line = (states, color, width, dash) =>
    stroke(view.context, states.map(([x, y]) => view.project([x, y, 0]).slice(0, 2)), color, width, { dash });

  function draw() {
    const c = view.context;
    const states = path();
    view.clear();
    for (const [x, y, r] of circles) {
      const [px, py] = view.project([x, y, 0]);
      c.beginPath();
      c.arc(px, py, r * view.scale, 0, 7);
      c.fillStyle = fade(colors.bad, 0.16);
      c.fill();
      c.strokeStyle = colors.bad;
      c.lineWidth = 1.5;
      c.stroke();
    }
    if (guess.length) line(guess, colors.muted, 1.5, [3, 6]);
    for (const { states: old } of results) line(old, colors.muted, 2);
    line(states, colors.s1, 3);
    states.forEach(([x, y], i) => {
      if (i % 5) return;
      const [px, py] = view.project([x, y, 0]);
      c.beginPath();
      c.arc(px, py, 3.5, 0, 7);
      c.fillStyle = colors.s1;
      c.fill();
    });
    // A price pushes the path away from the middle of its obstacle.
    const prices = groups(plan.prices(), 4);
    const most = Math.max(...prices.flat(), 1e-9);
    prices.forEach((row, i) => row.forEach((price, k) => {
      if (price < 0.02 * most || most < 1e-6) return;
      const [x, y] = states[i];
      const [dx, dy] = [x - circles[k][0], y - circles[k][1]];
      const long = (0.2 + (0.9 * price) / most) / Math.hypot(dx, dy);
      stroke(c, [view.project([x, y, 0]).slice(0, 2), view.project([x + dx * long, y + dy * long, 0]).slice(0, 2)], colors.s2, 2, { arrow: true });
    }));
    const now = states[Math.min(states.length - 1, Math.floor(clock / BEAT))];
    const [px, py] = view.project([now[0], now[1], 0]);
    for (const [dx, dy] of [[-7, -7], [7, -7], [-7, 7], [7, 7]]) {
      stroke(c, [[px, py], [px + dx, py + dy]], colors.ink, 2.5);
      c.beginPath();
      c.arc(px + dx, py + dy, 4.5, 0, 7);
      c.strokeStyle = colors.ink;
      c.lineWidth = 2;
      c.stroke();
    }
    [["Start", ends[0]], ["Goal", ends[1]]].forEach(([name, [x, y]], i) => {
      view.dot([x, y, 0], 7, i ? colors.good : colors.s1);
      view.text([x, y, 0], name, { dx: 0, dy: -14, align: "center" });
    });
    view.flush();

    lower.clear();
    const pushes = groups(plan.pushes(), 2);
    const total = pushes.length * BEAT;
    const plot = (i, name, values, limit) => {
      const half = lower.height / 2;
      const top = Math.max(1.35 * limit, Math.min(3 * limit, Math.max(...values) * 1.05));
      const at = new Plot(lower, { x: [0, total], y: [0, top], box: [44, i * half + 24, -12, i ? -36 : half - 8] });
      lower.context.fillStyle = fade(colors.bad, 0.12);
      lower.context.fillRect(at.left, at.top, at.right - at.left, at.py(limit) - at.top);
      at.axes({ x: i ? "Seconds" : "", y: name, xs: i ? undefined : [] });
      at.clip(() => at.line(values.map((v, k) => [k * BEAT, v]), colors.s1, 2));
    };
    plot(0, "Speed in m/s", states.map(([, , x, y]) => Math.hypot(x, y)), fastest.value);
    plot(1, "Acceleration in m/s²", pushes.map(([x, y]) => Math.hypot(x, y)), strongest.value);

    out.set({
      rounds: count, cost: last ? digits(last.cost) : "–", broken: last ? digits(last.broken, 2) : "–",
      raised: `${raised} times`, best: results.length ? digits(Math.min(...results.map((r) => r.cost))) : "–",
    });
    if (!count) say("The first guess is a smooth curve. It does not know the obstacles.");
    else if (!done) say(last.broken > 0.05 ? "The path still cuts through an obstacle or breaks another limit. The arrows show how hard the prices push." : "All limits are almost kept. The prices go up a few more times.");
    else if (last.broken > ENOUGH) say("No path found from this guess. Give it more time or higher limits, or try another first guess.");
    else if (results.length > 1) say(`Done after ${count} rounds. Different first guesses ended in ${results.length} different valleys, and each one is the best way in its own valley.`);
    else say(`Done after ${count} rounds. Every small change would cost more. Now try a first guess that bends to the other side.`);
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait += dt;
      if (auto.checked && wait > 0.05) {
        wait = 0;
        const end = performance.now() + 6;
        do round();
        while (count > 10 && !done && performance.now() < end);
      }
      if (done) {
        clock = (clock + dt) % (time.value + 0.8);
        dirty = true;
      }
      if (dirty || view.dirty || lower.dirty) draw();
      dirty = view.dirty = lower.dirty = false;
    },
  };
}
