// Round trips that move the prices until no loop pays any more.

import { View, colors, draggable } from "../view.js";
import { Plot } from "../plot.js";
import { groups } from "../fields.js";
import { NAMES, drawMarket, loopText, newMarket, randomChanges } from "../market.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";

const COUNT = NAMES.length;
/** Trades with a smaller profit do not matter. */
const TINY = 0.005;
const LINES = 6;

export function mount(root, wasm) {
  let market = null;
  let path = [];
  let best = [0, 0];
  let gain = 1;
  let curve = [];
  let trades = [];
  let dirty = true;
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const graph = new View(stage(left, "Four currencies. The round trip that pays is marked with its prices."), { flat: true });
  const chart = new View(stage(right, "Profit of the round trip for each amount, a curve with one peak"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const part = row.slider("Amount for the round trip", { min: 0, max: 250, value: 40, format: () => (best[0] ? digits((best[0] * part.value) / 100) : "–") }, () => (dirty = true));
  const go = row.button("Trade", () => trade(part.value / 100));
  const goBest = row.button("Trade the best amount", () => trade(1));
  const fee = row.slider("Fee for each trade", { min: 0, max: 3, step: 0.1, value: 0.3, format: (v) => `${v.toFixed(1)}%` }, () => look());
  row.button("New prices", () => load(randomChanges()));
  const out = readouts(root, { gain: "A tiny amount grows by", best: "Best amount", profit: "Best profit" });
  const list = h("tbody");
  const past = h("div", { class: "scroll-x", hidden: true }, h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["Trade", "Round trip", "Amount", "Profit"].map((name) => h("th", { scope: "col" }, name)))), list));
  root.append(past);

  function load(changes) {
    market?.free();
    market = newMarket(wasm, changes);
    trades = [];
    look();
  }

  /** Looks for a loop with the prices of now. */
  function look() {
    const search = market.search(fee.value / 100);
    path = [...search.path()];
    gain = search.gain;
    search.free();
    best = path.length ? [...market.best(Uint32Array.from(path), fee.value / 100)] : [0, 0];
    if (best[1] < TINY) {
      path = [];
      best = [0, 0];
    }
    curve = path.length ? groups(market.profits(Uint32Array.from(path), fee.value / 100, 2.5 * best[0], 120), 2) : [];
    go.disabled = goBest.disabled = !path.length;
    dirty = true;
  }

  function trade(share) {
    const amount = share * best[0];
    if (!path.length || amount === 0) return;
    const steps = market.trade(Uint32Array.from(path), amount, fee.value / 100);
    trades.push({ path, amount, profit: steps.at(-1) - amount });
    look();
  }

  function draw() {
    const rates = market.rates(fee.value / 100);
    const arrows = new Map();
    path.forEach((a, i) => {
      const key = a * COUNT + path[(i + 1) % path.length];
      arrows.set(key, { color: colors.s2, width: 4, text: `× ${digits(rates[key], 4)}` });
    });
    drawMarket(graph, arrows, []);

    chart.clear();
    const [amount, most] = best;
    const plot = new Plot(chart, { x: [0, 2.5 * (amount || 40)], y: [-1.4 * (most || 1), 1.4 * (most || 1)], box: [52, 26, -14, -40] });
    plot.axes({ x: path.length ? `Amount in ${NAMES[path[0]]}s` : "Amount", y: "Profit" });
    plot.line([[0, 0], [plot.x[1], 0]], colors.muted, 1);
    if (path.length) {
      plot.clip(() => plot.line(curve, colors.s1, 3));
      plot.line([[amount, 0], [amount, most]], colors.s1, 1.5, [3, 4]);
      plot.dot([amount, most], 5, colors.s1);
      plot.label(plot.px(amount), plot.py(most) - 12, "Best amount", { color: colors.s1, align: "center" });
      const mine = (part.value / 100) * amount;
      const at = curve.reduce((a, b) => (Math.abs(b[0] - mine) < Math.abs(a[0] - mine) ? b : a));
      plot.dot([mine, Math.max(plot.y[0], at[1])], 8, colors.s2);
    } else {
      plot.label((plot.left + plot.right) / 2, plot.py(0) - 16, "Every amount loses", { align: "center", color: colors.muted });
    }
    out.set({
      gain: path.length ? `${(100 * (gain - 1)).toFixed(2)}%` : "–",
      best: path.length ? `${digits(amount)} ${NAMES[path[0]]}s` : "–",
      profit: path.length ? digits(most) : "–",
    });
    past.hidden = !trades.length;
    list.replaceChildren(...trades.map((t, i) => h("tr", {}, h("td", {}, String(i + 1)), h("td", {}, loopText(t.path)), h("td", {}, digits(t.amount)), h("td", { "data-value": "traded" }, digits(t.profit)))).slice(-LINES).reverse());
    if (path.length) say(trades.length ? `${loopText(path)} still pays. Trade again.` : `${loopText(path)} pays. Each trade makes the currency that you buy a little more expensive.`);
    else if (trades.length) say(fee.value > 0 ? "No loop pays any more. The prices agree again, up to the fees." : "No loop pays any more. The trades have made the prices agree.");
    else say("No loop pays after the fees. Lower the fee or take new prices.");
    // Writes the amount next to the slider again, because the best one has changed.
    part.value = part.value;
  }

  draggable(chart, () => {
    if (!path.length) return [];
    const plot = new Plot(chart, { x: [0, 2.5 * best[0]], y: [-1.4 * best[1], 1.4 * best[1]], box: [52, 26, -14, -40] });
    const mine = (part.value / 100) * best[0];
    const at = curve.reduce((a, b) => (Math.abs(b[0] - mine) < Math.abs(a[0] - mine) ? b : a));
    return [plot.handle([mine, Math.max(plot.y[0], at[1])], (x) => {
      part.value = Math.round(Math.max(0, Math.min(250, (100 * x) / best[0])));
      dirty = true;
    }, 60)];
  });
  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || graph.dirty || chart.dirty) draw();
      dirty = graph.dirty = chart.dirty = false;
    },
  };
}
