// What a wrong guess of the chance does to someone who stakes by the formula.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { growth, percent } from "../money.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";

const POINTS = 401;

export function mount(root, { KellyBet, kellyGuesses, kellyShare }) {
  const canvas = stage(root, "Real growth for each chance that somebody believes in, for the full and for half of the Kelly share");
  const view = new View(canvas, { flat: true });
  legend(root, [["s1", "Kelly share of the guess"], ["s3", "Half of it"]]);
  const say = caption(root);
  const row = controls(root);
  const guess = row.slider("You believe", { min: 1, max: 99, value: 62, format: (v) => `${v}%` }, () => (view.dirty = true));
  const chance = row.slider("Real chance to win", { min: 1, max: 99, value: 55, format: (v) => `${v}%` }, () => change());
  const payout = row.slider("A win pays, for 1 staked", { min: 0.1, max: 5, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => change());
  const out = readouts(root, {
    stake: "Kelly stake for your guess",
    best: "Right stake",
    full: "Real growth with all of it",
    half: "Real growth with half of it",
  });

  let bet = null;
  let peak = [];
  let curves = [];

  function change() {
    bet?.free();
    bet = new KellyBet(chance.value / 100, payout.value, 1);
    peak = bet.peak();
    curves = [1, 0.5].map((part) => groups(kellyGuesses(chance.value / 100, payout.value, part, POINTS), 2)
      .filter(([, g]) => Number.isFinite(g))
      .map(([p, g]) => [100 * p, 100 * Math.expm1(g)]));
    view.dirty = true;
  }

  const plot = () => {
    const top = 100 * Math.expm1(Math.max(peak[1], 0.002)) * 1.45;
    return new Plot(view, { x: [0, 100], y: [-1.6 * top, top], box: [56, 26, -16, -40] });
  };

  /** Growth for a part of the Kelly stake, with the guess of the reader. */
  const real = (part) => bet.growth(part * kellyShare(guess.value / 100, payout.value));

  function draw() {
    view.clear();
    const p = plot();
    const [truth, mine] = [chance.value, guess.value];
    p.clip(() => {
      p.bar(0, 100, p.y[0], 0, fade(colors.bad, 0.07));
    });
    p.axes({ x: "Chance that you believe in, in %", y: "Real growth per round in %" });
    p.line([[0, 0], [100, 0]], colors.muted, 1);
    p.line([[truth, p.y[0]], [truth, p.y[1]]], colors.ink, 1.5, [6, 5]);
    p.clip(() => {
      p.line(curves[1], colors.s3, 3);
      p.line(curves[0], colors.s1, 3);
    });
    const truthLeft = truth > mine ? p.px(truth) < p.right - 80 : p.px(truth) < p.left + 80;
    p.label(p.px(truth) + (truthLeft ? 7 : -7), p.bottom - 10, "Real chance", { align: truthLeft ? "left" : "right" });
    p.line([[mine, p.y[0]], [mine, p.y[1]]], colors.s2, 1.5, [3, 4]);
    for (const [part, color] of [[0.5, "s3"], [1, "s1"]])
      p.dot([mine, Math.max(p.y[0] * 0.97, 100 * Math.expm1(real(part)))], 6, colors[color]);
    p.dot([mine, p.y[1] * 0.9], 8, colors.s2);
    const left = p.px(mine) > p.right - 100;
    p.label(p.px(mine) + (left ? -13 : 13), p.py(p.y[1] * 0.9) + 5, "Your guess", { color: colors.s2, align: left ? "right" : "left" });

    const [full, half] = [real(1), real(0.5)];
    out.set({
      stake: percent(kellyShare(mine / 100, payout.value), 1),
      best: percent(peak[0], 1),
      full: growth(full),
      half: growth(half),
    });
    if (mine === truth) say("Your guess is right, so the full Kelly share has the highest growth. Half of it gives up about a quarter of the growth.");
    else if (full < 0 && half > 0) say("Your guess is too high. The full stake loses money in the long run, and half of it still grows.");
    else if (full < 0) say("Your guess is far too high. Even half of the stake is too much.");
    else if (mine > truth) say("Your guess is too high, so the stake is too high, and the growth is lower than it could be.");
    else say("Your guess is too low. You miss some growth, but a stake that is too small never shrinks the typical money of a good bet.");
  }

  draggable(view, () => {
    const p = plot();
    return [p.handle([guess.value, p.y[1] * 0.9], (x) => (guess.value = Math.round(Math.max(1, Math.min(99, x)))))];
  });
  change();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
