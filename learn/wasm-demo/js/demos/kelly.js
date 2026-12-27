// The growth of the money against the share that is staked: a curve with one peak.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { growth, money, percent } from "../money.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";

const POINTS = 401;
const ROUNDS = 100;

export function mount(root, { KellyBet }) {
  const canvas = stage(root, "Growth of the money per round for each share that you can stake, with one peak");
  const view = new View(canvas, { flat: true });
  legend(root, [["s1", "Typical player"], ["muted", "Average of all players"], ["s2", "You"]]);
  const say = caption(root);
  const row = controls(root);
  const stake = row.slider("Your stake", { min: 0, max: 100, value: 45, format: (v) => `${v}%` }, () => (view.dirty = true));
  const chance = row.slider("Chance to win", { min: 1, max: 99, value: 60, format: (v) => `${v}%` }, () => change());
  const payout = row.slider("A win pays, for 1 staked", { min: 0.1, max: 5, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => change());
  const count = row.slider("Bets at the same time", { min: 1, max: 20, value: 1 }, () => change());
  const out = readouts(root, {
    best: "Best share (Kelly)",
    growth: "Your growth per round",
    typical: `Typical money after ${ROUNDS} rounds, from 100`,
    average: `Average money after ${ROUNDS} rounds`,
  });

  let bet = null;
  let peak = [];
  let curve = [];

  function change() {
    bet?.free();
    bet = new KellyBet(chance.value / 100, payout.value, count.value);
    peak = bet.peak();
    curve = groups(bet.curve(POINTS), 2).filter(([, g]) => Number.isFinite(g));
    view.dirty = true;
  }

  function sentence(share) {
    const [best, , zero] = peak;
    if (best === 0) return "This bet is not in your favor. Every stake shrinks the money, so the best share is zero.";
    if (Math.abs(share - best) < 0.0051) return "This is the peak. No other share lets the money grow faster in the long run.";
    if (share < best) return "You stake less than the best share. The money grows more slowly, and it also swings less.";
    if (share < zero || Number.isNaN(zero)) return "You stake too much. The money would grow faster with less at stake.";
    return `You stake more than ${percent(zero)}. Each bet is in your favor, and still the money of a typical player shrinks.`;
  }

  const plot = () => {
    const top = 100 * Math.expm1(Math.max(peak[1], 0.002)) * 1.4;
    return new Plot(view, { x: [0, 100], y: [-top, top], box: [56, 26, -16, -40] });
  };

  function move(x) {
    stake.value = Math.round(Math.max(0, Math.min(100, x)));
  }

  function draw() {
    view.clear();
    const p = plot();
    const [best, most, zero] = peak;
    const share = stake.value / 100;
    const points = curve.map(([f, g]) => [100 * f, 100 * Math.expm1(g)]);
    p.clip(() => {
      p.band(points.map(([x, y]) => [x, 0, Math.max(0, y)]), fade(colors.good, 0.16));
      p.band(points.map(([x, y]) => [x, Math.min(0, y), 0]), fade(colors.bad, 0.13));
    });
    p.axes({ x: "Share of the money at stake in %", y: "Growth per round in %" });
    p.clip(() => {
      p.line([[0, 0], [100, 0]], colors.muted, 1);
      p.line([[0, 0], [100, 100 * Math.expm1(bet.averageGrowth(1))]], colors.muted, 1.5, [6, 5]);
      p.line(points, colors.s1, 3);
    });
    if (best > 0) {
      const [x, y] = [100 * best, 100 * Math.expm1(most)];
      p.line([[x, 0], [x, y]], colors.s1, 1.5, [3, 4]);
      p.dot([x, y], 5, colors.s1);
      const right = p.px(x) > p.right - 90;
      p.label(p.px(x) + (right ? -8 : 0), p.py(y) - 12, `Best: ${percent(best, best < 0.1 ? 1 : 0)}`, { align: right ? "right" : "center", color: colors.s1 });
      const rise = 100 * Math.expm1(bet.averageGrowth(1));
      // The name of the dashed line, if there is room to the left of it. The legend has it too.
      const at = Math.min(97, (100 * 0.88 * p.y[1]) / rise);
      if (p.px(at) - p.left > 80) p.label(p.px(at) - 10, p.py((rise * at) / 100) + 4, "Average", { color: colors.muted, align: "right" });
      if (!Number.isNaN(zero)) {
        p.dot([100 * zero, 0], 4, colors.bad);
        const late = p.px(100 * zero) > p.right - 90;
        p.label(p.px(100 * zero) + (late ? -10 : 10), p.py(0) - 9, `No growth: ${percent(zero)}`, { color: colors.bad, align: late ? "right" : "left" });
      }
    }
    const mine = bet.growth(share);
    const height = Math.max(p.y[0] * 0.97, 100 * Math.expm1(mine));
    p.line([[100 * share, 0], [100 * share, height]], colors.s2, 1.5, [3, 4]);
    p.dot([100 * share, height], 8, colors.s2);
    const side = p.px(100 * share) > p.right - 60 ? "right" : "left";
    p.label(p.px(100 * share) + (side === "left" ? 13 : -13), p.py(height) + 5, "You", { color: colors.s2, align: side });
    out.set({
      best: percent(best, 1),
      growth: mine === -Infinity ? "−100%" : growth(mine),
      typical: money(ROUNDS * mine),
      average: money(ROUNDS * bet.averageGrowth(share)),
    });
    say(sentence(share));
  }

  draggable(view, () => {
    const p = plot();
    const height = Math.max(p.y[0] * 0.97, 100 * Math.expm1(bet.growth(stake.value / 100)));
    return [p.handle([stake.value, height], move)];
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
