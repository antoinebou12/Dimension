// Sixteen carts practice at the same time, and a large one shows what their network can do now.

import { View, colors, fade } from "../view.js";
import { letters } from "../flat.js";
import { lineChart } from "../chart.js";
import { drawCart, drawProgress, drawPush, drawTrack, trackIn } from "../cart-pole.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const METHODS = [["reinforce", "REINFORCE"], ["baseline", "With a baseline"], ["ppo", "PPO"]];
/** Practice, in seconds of each cart per real second. */
const SPEEDS = [0, 1, 2, 4, 8, 16, 32];
/** Decisions per second, and episodes that count for the mean. */
const [RATE, RECENT] = [50, 30];
/** How long an episode can be, and which mean counts as learned. */
const TASKS = { balance: { most: 500, goal: 475 }, swing: { most: 250, goal: 180 } };

export function mount(root, { PoleSchool }) {
  const method = choice(root, "How it learns", METHODS, "ppo", () => restart());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div", {}, h("h3", {}, "Practice")), h("div", {}, h("h3", {}, "What the network can do now"))];
  pair.append(left, right);
  const classroom = new View(stage(left, "Sixteen carts practice with the same network. The bar under each one shows how long its pole has been up", "schoolroom"), { flat: true });
  const canvas = stage(right, "One large cart, driven by the network or by you. Use the arrow keys to drive", "schoolroom");
  canvas.tabIndex = 0;
  const large = new View(canvas, { flat: true });
  const say = caption(root);

  const bar = controls(root);
  const task = bar.select("Task", [["balance", "Hold the pole up"], ["swing", "Swing it up from below"]], "balance", () => restart());
  const speed = bar.slider("Practice", { min: 0, max: SPEEDS.length - 1, value: 2, format: (i) => (SPEEDS[i] ? `${SPEEDS[i]}× real time` : "stopped") });
  bar.button("Start again", () => restart());
  bar.button("Other random numbers", () => {
    seed++;
    restart();
  });
  const mine = controls(root);
  const driver = mine.toggle("You drive the large cart", false, () => again());
  const pace = mine.select("Speed of the large cart", [["1", "Real time"], ["0.5", "Half"], ["0.25", "A quarter"]], "1");
  for (const [side, name] of [[-1, "◀ Left"], [1, "Right ▶"]]) {
    const button = mine.button(name, () => press(side, 0.12));
    button.addEventListener("pointerdown", () => press(side, Infinity));
    for (const end of ["pointerup", "pointerleave", "pointercancel"]) button.addEventListener(end, () => (held = 0));
  }
  const out = readouts(root, { practice: "Practice of all carts", mean: `Mean of the last ${RECENT} episodes`, learned: "Learned after", record: "Large cart, longest time" });
  const chart = lineChart(root, { title: `Reward per episode, mean of the last ${RECENT}`, x: "Seconds of practice, all carts together", y: "Reward", format: (v) => digits(v, 3), height: 220 });

  let school = null;
  let seed = 1;
  let owed = 0;
  let history = [];
  let curve = [];
  let old = [];
  let learned = null;
  let show = null;
  let clock = 0;
  let up = 0;
  let record = 0;
  let rest = 0;
  let steer = 0;
  let held = 0;
  let nudge = 0;
  let turn = 1;
  let wait = 0;
  let fresh = false;
  let dirty = true;
  let last = "";

  function restart() {
    const name = METHODS.find(([id]) => id === method.value)[1];
    if (school && curve.length > 3 && last.startsWith(task.value)) old = [...old.slice(-3), { name: last.split("|")[1], quiet: true, points: curve }];
    else if (!last.startsWith(task.value)) old = [];
    last = `${task.value}|${name}`;
    school?.free();
    school = new PoleSchool(method.value, task.value, seed);
    [history, curve, learned, owed] = [[], [], null, 0];
    again();
    plot();
  }

  /** A new try of the large cart. */
  function again() {
    school.restartShow();
    show = null;
    [up, rest, record, held] = [0, 0, 0, 0];
    dirty = true;
  }

  /** Steers for a while, or pushes the cart if the network drives. */
  function press(side, seconds) {
    if (driver.checked) {
      steer = side;
      held = seconds;
    } else if (seconds < 1) nudge += side;
  }
  canvas.addEventListener("keydown", (e) => {
    const side = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!side) return;
    e.preventDefault();
    if (driver.checked) press(side, Infinity);
    else if (!e.repeat) nudge += side;
  });
  canvas.addEventListener("keyup", () => (held = 0));
  canvas.addEventListener("blur", () => (held = 0));

  function practice(dt) {
    owed = Math.min(owed + dt * SPEEDS[speed.value] * RATE, 200);
    const end = performance.now() + 8;
    // Lessons happen between two steps of the carts, in small parts, so that the page stays smooth.
    while (owed >= 1 && performance.now() < end) if (school.advance()) owed--;
    const fresh = school.episodes(history.length);
    for (let i = 0; i < fresh.length; i += 2) {
      history.push(fresh[i + 1]);
      if (history.length < RECENT) continue;
      const mean = history.slice(-RECENT).reduce((a, b) => a + b, 0) / RECENT;
      if (!curve.length || fresh[i] > curve.at(-1)[0] * 1.02 + 0.5) curve.push([fresh[i], mean]);
      if (learned === null && mean >= TASKS[task.value].goal) learned = fresh[i];
    }
    return fresh.length > 0;
  }

  function plot() {
    const name = METHODS.find(([id]) => id === method.value)[1];
    chart.update({ series: [...old, { name, color: "s1", points: curve.length ? curve : [[0, 0]] }] });
  }

  function driveLarge(dt) {
    if (rest > 0) {
      rest -= dt;
      if (rest <= 0) {
        school.restartShow();
        up = 0;
        show = null;
      }
      return;
    }
    clock = Math.min(clock + dt * Number(pace.value), 0.1);
    while (clock >= 1 / RATE) {
      clock -= 1 / RATE;
      let side = 0;
      if (driver.checked) {
        // The motor only knows full force. Left and right in turn is almost the same as nothing.
        turn = -turn;
        side = held > 0 ? steer : turn;
      }
      const state = school.drive(side, 1.2 * nudge);
      nudge = 0;
      show = { place: state[0], angle: state[2], chance: state[4], side: held > 0 || !driver.checked ? state[5] : 0 };
      const stands = task.value === "balance" || Math.cos(show.angle) > 0.95;
      up = stands ? up + 1 / RATE : 0;
      record = Math.max(record, up);
      if (state[6]) {
        rest = 0.9;
        break;
      }
    }
    if (held !== Infinity) held = Math.max(0, held - dt);
  }

  function drawClassroom() {
    const c = classroom.context;
    const carts = school.carts();
    const [width, height] = [classroom.width / 4, classroom.height / 4];
    const high = task.value === "swing" ? { up: 1.1, down: 1.1 } : { up: 1.15, down: 0.45 };
    classroom.clear();
    for (let i = 0; i < 16; i++) {
      const [place, angle, age, waiting] = carts.slice(4 * i, 4 * i + 4);
      const [x, y] = [(i % 4) * width, Math.floor(i / 4) * height];
      const track = trackIn(x + 4, y + 4, width - 8, height - 18, { ...high, side: 0.3 });
      drawTrack(c, track, 1);
      drawCart(c, track, place, angle, { alpha: waiting ? 0.3 : 1 });
      drawProgress(c, x + 10, y + height - 10, width - 20, age, waiting ? colors.muted : colors.good);
    }
  }

  function drawLarge() {
    const c = large.context;
    large.clear();
    const high = task.value === "swing" ? { up: 1.2, down: 1.2 } : { up: 1.3, down: 0.6 };
    const track = trackIn(10, 10, large.width - 20, large.height - 20, high);
    drawTrack(c, track);
    if (!show) return;
    drawCart(c, track, show.place, show.angle, { alpha: rest > 0 ? 0.4 : 1 });
    if (driver.checked) drawPush(c, track, show.place, show.side);
    else {
      // How sure the network is of each side.
      drawPush(c, track, show.place, show.chance, fade(colors.ink, 0.25 + 0.75 * show.chance));
      drawPush(c, track, show.place, show.chance - 1, fade(colors.ink, 1 - 0.75 * show.chance));
    }
    letters(c, rest > 0 ? "Again" : `${up.toFixed(1)} s`, large.width - 12, 18, { align: "right", size: 15 });
  }

  function talk() {
    const { most, goal } = TASKS[task.value];
    const mean = history.length >= RECENT ? curve.at(-1)?.[1] : null;
    const seconds = school.seconds;
    out.set({
      practice: `${Math.round(seconds).toLocaleString("en-US")} s`,
      mean: mean == null ? "–" : `${mean.toFixed(0)} of ${most}`,
      learned: learned === null ? "not yet" : `${Math.round(learned).toLocaleString("en-US")} s`,
      record: `${record.toFixed(1)} s`,
    });
    if (driver.checked) say(task.value === "balance" ? "Hold the arrow keys or the buttons. The cart has to run after the pole, to the side where it falls." : "Swing the pole up with the arrow keys. A single push is not enough, so you have to go back and forth.");
    else if (learned !== null) say(`Learned after ${Math.round(learned)} seconds of practice. Push the large cart, or drive it yourself.`);
    else if (mean == null) say("The network knows nothing, so it pushes left and right by chance.");
    else if (mean < 0.3 * goal) say("The first episodes are over, and actions before a fall already get less likely.");
    else say("The network gets better. The bars under the carts grow longer.");
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (practice(dt)) fresh = true;
      driveLarge(dt);
      drawClassroom();
      drawLarge();
      wait -= dt;
      if (wait <= 0 || dirty) {
        wait = 0.3;
        talk();
        if (fresh || dirty) plot();
        fresh = false;
      }
      dirty = false;
    },
  };
}
