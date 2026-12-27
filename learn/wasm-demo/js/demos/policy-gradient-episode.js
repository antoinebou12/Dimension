// One episode of a half-trained network, and what the network learns from it.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups } from "../flat.js";
import { drawCart, drawPush, drawTrack, trackIn } from "../cart-pole.js";
import { caption, choice, controls, h, player, readouts, stage } from "../ui.js";
import { signed } from "../reward-map.js";

const NAMES = ["place", "angle", "side", "chance", "earned", "worth", "advantage"];
const TIME = 0.02;

export function mount(root, { PoleSchool, OneLesson }) {
  const weight = choice(root, "Weight of each action", [["earned", "All that was earned after it"], ["advantage", "Better or worse than expected"]], "advantage", () => learn());
  const split = h("div", { class: "main-side" });
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  root.append(split);
  const plots = new View(stage(left, "Three charts over the time of the episode: what was earned and expected, the weight of each action, and how its chance changes", "tall"), { flat: true });
  const small = new View(stage(side, "The cart at the chosen moment", "small"), { flat: true });
  const out = readouts(side, { action: "Action", earned: "Earned from here on", worth: "Expected", weight: "Weight", change: "Its chance changes by" });
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.04, onChange: () => (dirty = true) });
  const bar = controls(root);
  const before = bar.slider("Practice before", { min: 0, max: 400, step: 20, value: 100, format: (v) => `${v} s` }, () => begin());
  const length = bar.slider("Size of the change", { min: 0.05, max: 1, step: 0.05, value: 0.3, format: (v) => v.toFixed(2) }, () => learn());
  bar.button("Another episode", () => {
    seed++;
    play();
  });

  let school = null;
  let lesson = null;
  let seed = 2;
  let rows = [];
  let changes = [];
  let dirty = true;

  function begin() {
    school?.free();
    school = new PoleSchool("baseline", "balance", 1);
    lesson?.free();
    lesson = null;
  }

  function play() {
    if (!school || school.seconds < before.value) return;
    lesson?.free();
    lesson = new OneLesson(school, seed);
    rows = groups(lesson.steps(), NAMES.length).map((row) => Object.fromEntries(NAMES.map((name, i) => [name, row[i]])));
    learn();
    steps.setMax(rows.length - 1, rows.length - 1);
  }

  function learn() {
    if (!lesson) return;
    changes = Array.from(lesson.learn(weight.value === "advantage", length.value));
    dirty = true;
  }

  function draw() {
    const time = rows.length * TIME;
    const now = rows[steps.step];
    const part = plots.height / 3;
    const c = plots.context;
    plots.clear();
    const plotAt = (i, y) => new Plot(plots, { x: [0, time], y, box: [48, i * part + 24, -12, (i + 1) * part - (i === 2 ? 36 : 22)] });
    const line = (key) => rows.map((row, i) => [i * TIME, row[key]]);
    const cursor = (plot) => plot.line([[(steps.step + 0.5) * TIME, plot.y[0]], [(steps.step + 0.5) * TIME, plot.y[1]]], fade(colors.ink, 0.5), 1.5);
    const extent = (list) => {
      const most = Math.max(...list.map(Math.abs), 1e-3) * 1.1;
      return list.some((v) => v < 0) ? [-most, most] : [0, most];
    };

    const first = plotAt(0, [0, Math.max(20, ...rows.map((r) => Math.max(r.earned, r.worth))) * 1.1]);
    first.axes({ y: "Rewards: earned from here on, and expected", xs: [] });
    first.line(line("earned"), colors.s1, 2.5);
    first.line(line("worth"), colors.s2, 2.5, [6, 4]);
    first.label(first.right - 4, first.top + 10, "earned", { align: "right", color: colors.s1 });
    first.label(first.right - 4, first.top + 26, "expected", { align: "right", color: colors.s2 });
    cursor(first);

    const weights = rows.map((row) => row[weight.value]);
    const second = plotAt(1, extent(weights));
    second.axes({ y: "Weight of each action", xs: [] });
    weights.forEach((v, i) => second.bar(i * TIME, (i + 0.85) * TIME, Math.min(0, v), Math.max(0, v), v > 0 ? colors.good : colors.bad));
    cursor(second);

    const last = plotAt(2, extent(changes.map((v) => 100 * v)));
    last.axes({ x: "Seconds", y: "Change of its chance in percentage points" });
    changes.forEach((v, i) => last.bar(i * TIME, (i + 0.85) * TIME, Math.min(0, 100 * v), Math.max(0, 100 * v), v > 0 ? colors.good : colors.bad));
    cursor(last);

    small.clear();
    const track = trackIn(6, 6, small.width - 12, small.height - 12, { up: 1.2, down: 0.4 });
    drawTrack(small.context, track);
    drawCart(small.context, track, now.place, now.angle);
    drawPush(small.context, track, now.place, 0.8 * now.side);

    const change = changes[steps.step];
    const more = changes.filter((v) => v > 0).length / changes.length;
    out.set({
      action: `${now.side > 0 ? "right" : "left"}, chance ${Math.round(100 * now.chance)}%`,
      earned: now.earned.toFixed(1), worth: now.worth.toFixed(1),
      weight: signed(now[weight.value], 1), change: `${signed(100 * change, 1)} points`,
    });
    const share = `${Math.round(100 * more)}% of its actions get more likely`;
    if (weight.value === "earned") say(`Every reward is positive, so every action pulls for itself, also the bad ones just before the end. ${share}.`);
    else if (rows.length < 500) say(`The pole fell after ${time.toFixed(1)} seconds. The value network expected more, so the last actions get a negative weight. ${share}.`);
    else say(`The pole stayed up for the whole episode. ${share}.`);
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!lesson) {
        const end = performance.now() + 8;
        while (school.seconds < before.value && performance.now() < end) school.advance();
        if (school.seconds >= before.value) play();
        else return say(`The network practices: ${Math.round(school.seconds)} of ${before.value} seconds.`);
      }
      steps.tick(dt);
      if (dirty || plots.dirty || small.dirty) draw();
      dirty = plots.dirty = small.dirty = false;
    },
  };
}
