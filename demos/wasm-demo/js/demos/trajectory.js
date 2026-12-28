// A plan that swings a pole up with a weak motor, round by round, and a cart that follows it.

import { View, colors, fade, sequential } from "../view.js";
import { Plot } from "../plot.js";
import { Queue, groups, letters } from "../flat.js";
import { drawCart, drawPush, drawTrack, tip, trackIn } from "../cart-pole.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";

/** Seconds of a step, most rounds, and how far a finished plan may break a limit. */
const [TICK, MOST, ENOUGH] = [0.05, 400, 1e-4];
/** Seconds that the cart holds the pole up after the plan. */
const HOLD = 3;

export function mount(root, { SwingPlan }) {
  const main = stage(root, "A cart on its track, with many pictures of the pole during the plan, and the path of its tip", "tall");
  const say = caption(root);
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const lower = new View(stage(left, "The force over time, between its two limits, and the price of the limit", "low"), { flat: true });
  const out = readouts(side, { rounds: "Rounds until it is done", cost: "Effort", broken: "Worst broken limit", part: "Part of the change taken" });
  const steps = player(root, { label: "Round", interval: 0.05, onChange: () => (dirty = true) });
  const bar = controls(root);
  const force = bar.slider("Largest force", { min: 2, max: 15, step: 0.5, value: 4, format: (v) => `${v.toFixed(1)} N` }, () => begin());
  const time = bar.slider("Time to get up", { min: 2, max: 8, step: 0.5, value: 5, format: (v) => `${v.toFixed(1)} s` }, () => begin());
  const track = bar.slider("Track to each side", { min: 0.5, max: 2.4, step: 0.1, value: 0.8, format: (v) => `${v.toFixed(1)} m` }, () => begin());
  const correct = bar.toggle("Correct on the way", true);
  for (const [name, kick] of [["◀ Push the cart", -1], ["Push the cart ▶", 1]]) bar.button(name, () => (nudge = 0.8 * kick));

  const view = new View(main, { flat: true });
  const queue = new Queue(8);
  let plan = null;
  let rounds = [];
  let done = false;
  let clock = 0;
  let step = 0;
  let live = null;
  let nudge = 0;
  let dirty = true;
  let redo = true;

  /** Plans again. The rounds are computed in the pauses between two frames. */
  function begin() {
    redo = true;
  }

  function keep(numbers) {
    const [cost, broken, part, raised] = numbers;
    rounds.push({ cost, broken, part, raised, states: groups(Float64Array.from(plan.states()), 4), pushes: Array.from(plan.pushes()), prices: Array.from(plan.prices()) });
  }

  function start() {
    redo = false;
    plan?.free();
    plan = new SwingPlan(force.value, track.value, time.value);
    [rounds, done, clock, step, live] = [[], false, 0, 0, null];
    keep([0, Math.PI, 0, 0]);
    queue.start(MOST, () => {
      if (done) return;
      const numbers = Array.from(plan.round());
      keep(numbers);
      done = numbers[3] === 1 && numbers[1] <= ENOUGH;
    });
    steps.restart();
  }

  const chosen = () => rounds[Math.min(steps.step, rounds.length - 1)];
  const atEnd = () => (queue.done || done) && steps.step >= rounds.length - 1;

  /** Moves the cart along the chosen round. The last round runs in the real motion, with pushes. */
  function run(dt) {
    clock += dt;
    if (clock < TICK) return false;
    clock = Math.min(clock - TICK, TICK);
    const count = rounds[0].pushes.length;
    const most = count + (atEnd() ? HOLD / TICK : 0.6 / TICK);
    if (step >= most || !live) {
      step = 0;
      plan.restart(0);
      live = { place: 0, angle: Math.PI, force: 0 };
      return true;
    }
    if (atEnd()) {
      const [place, , angle, , push] = plan.follow(step, correct.checked, nudge);
      live = { place, angle, force: push };
      nudge = 0;
    } else {
      const { states, pushes } = chosen();
      const now = states[Math.min(step + 1, count)];
      live = { place: now[0], angle: now[2], force: pushes[step] ?? 0 };
    }
    step++;
    return true;
  }

  function draw() {
    const { states, pushes, prices, cost, broken, part } = chosen();
    const c = view.context;
    view.clear();
    const at = trackIn(10, 8, view.width - 20, view.height - 16, { up: 1.2, down: 1.2 });
    // The ends of the track that this plan may not cross.
    const half = track.value * at.scale;
    c.fillStyle = fade(colors.bad, 0.12);
    c.fillRect(0, 0, at.x - half, view.height);
    c.fillRect(at.x + half, 0, view.width - at.x - half, view.height);
    drawTrack(c, at);
    const every = Math.max(1, Math.round(states.length / 34));
    states.forEach((state, i) => {
      if (i % every && i !== states.length - 1) return;
      drawCart(c, at, state[0], state[2], { alpha: 0.16, pole: sequential(0.25 + (0.75 * i) / states.length) });
    });
    c.lineWidth = 2;
    for (let i = 1; i < states.length; i++) {
      c.beginPath();
      c.moveTo(...tip(at, states[i - 1][0], states[i - 1][2]));
      c.lineTo(...tip(at, states[i][0], states[i][2]));
      c.strokeStyle = sequential(0.25 + (0.75 * i) / states.length);
      c.stroke();
    }
    if (live) {
      drawCart(c, at, live.place, live.angle);
      drawPush(c, at, live.place, live.force / force.value);
      letters(c, `${Math.min(step * TICK, 99).toFixed(1)} s`, view.width - 14, 18, { align: "right", size: 15 });
    }

    const limit = force.value;
    const most = Math.max(limit * 1.3, ...pushes.map(Math.abs)) * 1.05;
    const total = pushes.length * TICK;
    const plot = new Plot(lower, { x: [0, total], y: [-most, most], box: [44, 24, -12, -36] });
    lower.clear();
    lower.context.fillStyle = fade(colors.bad, 0.12);
    lower.context.fillRect(plot.left, plot.top, plot.right - plot.left, plot.py(limit) - plot.top);
    lower.context.fillRect(plot.left, plot.py(-limit), plot.right - plot.left, plot.bottom - plot.py(-limit));
    plot.axes({ x: "Seconds", y: "Force in N, and the price of its limit" });
    const high = Math.max(...prices.map(Math.abs), 1e-9);
    prices.forEach((price, i) => {
      if (price) plot.bar(i * TICK, (i + 1) * TICK, Math.min(0, (price / high) * limit), Math.max(0, (price / high) * limit), fade(colors.s2, 0.45));
    });
    plot.line(pushes.flatMap((push, i) => [[i * TICK, push], [(i + 1) * TICK, push]]), colors.s1, 2);
    if (step <= pushes.length) plot.line([[step * TICK, -most], [step * TICK, most]], fade(colors.ink, 0.4), 1.5);

    const first = steps.step === 0;
    out.set({
      rounds: done ? rounds.length - 1 : queue.done ? "not found" : `${rounds.length - 1} …`,
      cost: first ? "0" : digits(cost), broken: digits(broken, 2), part: first ? "–" : part ? `${digits(100 * part, 3)}%` : "none",
    });
    if (!done && queue.done) say("This method found no plan that is up in time and keeps the limits. Try more force, more time or a longer track.");
    else if (first) say("The first guess: do nothing. The pole hangs, and the plan ends far away from its goal.");
    else if (!atEnd()) say(broken > 0.1 ? "The plan still breaks a limit or misses the goal. The next rounds make that more expensive." : "The plan is almost right. Now it only gets better in small steps.");
    else if (step > pushes.length) say(correct.checked ? "The plan is over. The same method also gives the gains that hold the pole up." : "The plan is over, and nothing holds the pole.");
    else say(correct.checked ? "The finished plan in the real motion. Push the cart, and see how the gains correct it." : "The cart follows the list of forces and does not look. Push it once, and it misses the goal.");
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (redo) start();
      const working = !queue.done && !done;
      if (working) queue.run();
      if (working && (done || queue.done)) steps.setMax(rounds.length - 1);
      steps.tick(dt);
      if (run(dt) || working || dirty || view.dirty || lower.dirty) draw();
      dirty = view.dirty = lower.dirty = false;
    },
  };
}
