// The search of Bellman and Ford for a round trip that pays.

import { View, colors } from "../view.js";
import { groups } from "../fields.js";
import { NAMES, PAIRS, drawMarket, loopText, newMarket, randomChanges } from "../market.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";

const START = 100;
const COUNT = NAMES.length;
/** A price can be this far from the one that fits, in percent. */
const RANGE = 10;

export function mount(root, wasm) {
  const canvas = stage(root, "Four currencies with arrows for the trades between them. A round trip that pays is marked.");
  const view = new View(canvas, { flat: true });
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.9, onChange: () => (view.dirty = true) });
  const row = controls(root);
  const fee = row.slider("Fee for each trade", { min: 0, max: 5, step: 0.1, value: 0.5, format: (v) => `${v.toFixed(1)}%` }, () => change());
  row.button("Prices that agree", () => load(PAIRS.map(() => 0)));
  row.button("Other prices", () => load(randomChanges()));
  const out = readouts(root, { loop: "Loop that pays", gain: `${START} units become` });

  // Prices of a pair can be moved in one direction. The other direction follows.
  let changes = PAIRS.map(([, , percent]) => percent);
  const cells = new Map();
  const rows = NAMES.map((from, i) => h("tr", {}, h("th", { scope: "row", style: "vertical-align: top; white-space: normal" }, `1 ${from} buys`),
    ...NAMES.map((to, j) => {
      if (i === j) return h("td");
      const [rate, length] = [h("output", { "data-value": `rate-${i}-${j}` }), h("small", { "data-value": `length-${i}-${j}` })];
      const cell = h("td", { style: "vertical-align: top; padding-left: 0.4rem" }, rate, " ", length);
      const pair = PAIRS.findIndex(([a, b]) => a === i && b === j);
      const input = pair < 0 ? null : h("input", {
        type: "range", min: -RANGE, max: RANGE, step: 0.5, "aria-label": `Price of 1 ${from} in ${to}s`,
        oninput: () => {
          changes[pair] = Number(input.value);
          change();
        },
      });
      if (input) cell.append(input);
      cells.set(i * COUNT + j, { cell, rate, length, input, pair });
      return cell;
    })));
  root.append(h("div", { class: "scroll-x" }, h("table", { class: "chances" },
    h("thead", {}, h("tr", {}, h("th"), ...NAMES.map((name) => h("th", { scope: "col", style: "padding-left: 0.4rem" }, `${name}s`)))),
    h("tbody", {}, ...rows))));

  let improvements = [];
  let path = [];
  let gain = 1;
  let rates = [];

  function load(next) {
    changes = next;
    change();
  }

  function change() {
    const market = newMarket(wasm, changes);
    const search = market.search(fee.value / 100);
    rates = market.rates(fee.value / 100);
    improvements = groups(search.improvements(), 4);
    path = [...search.path()];
    gain = search.gain;
    search.free();
    market.free();
    const loop = new Set(path.map((from, i) => from * COUNT + path[(i + 1) % path.length]));
    for (const [key, { cell, rate, length, input, pair }] of cells) {
      rate.textContent = digits(rates[key], 4);
      length.textContent = `(${(-Math.log(rates[key])).toFixed(3).replace("-", "−")})`;
      cell.style.boxShadow = loop.has(key) ? "inset 3px 0 var(--s2)" : "";
      if (input) input.value = changes[pair];
    }
    out.set({ loop: path.length ? loopText(path) : "none", gain: path.length ? `${digits(START * gain, 5)}` : "–" });
    const last = improvements.length + 1;
    steps.setMax(last, last);
    view.dirty = true;
  }

  const amount = (length) => digits(START * Math.exp(-length), 4);

  function draw() {
    const now = steps.step;
    const best = [0, ...Array(COUNT - 1).fill(Infinity)];
    const from = Array(COUNT).fill(-1);
    improvements.slice(0, now).forEach(([, a, b, length]) => {
      best[b] = length;
      from[b] = a;
    });
    const arrows = new Map();
    const done = now > improvements.length;
    if (done && path.length) {
      path.forEach((a, i) => {
        const key = a * COUNT + path[(i + 1) % path.length];
        arrows.set(key, { color: colors.s2, width: 4, text: `× ${digits(rates[key], 4)}` });
      });
    } else {
      from.forEach((a, b) => a >= 0 && arrows.set(a * COUNT + b, { color: colors.s1, width: 2 }));
      if (!done && now > 0) {
        const [, a, b] = improvements[now - 1];
        arrows.set(a * COUNT + b, { color: colors.s1, width: 5, text: `× ${digits(rates[a * COUNT + b], 4)}` });
      }
    }
    const current = !done && now > 0 ? improvements[now - 1][2] : -1;
    // On a loop, the amounts go around once from its first currency.
    const around = Array(COUNT).fill(null);
    if (done && path.length) {
      let length = 0;
      path.forEach((a, i) => {
        around[a] = [amount(length), colors.s2];
        length -= Math.log(rates[a * COUNT + path[(i + 1) % path.length]]);
      });
      around[path[0]] = [`${amount(0)} → ${amount(length)}`, colors.s2];
    }
    drawMarket(view, arrows, done && path.length ? around : best.map((length, i) => [length === Infinity ? "?" : amount(length), i === current ? colors.s1 : colors.muted]));

    if (now === 0) say(`You have ${START} ${NAMES[0]}s. Which amount of each other currency can they become? Nobody knows yet.`);
    else if (!done) {
      const [round, a, b, length] = improvements[now - 1];
      const before = improvements.slice(0, now - 1).findLast(([, , to]) => to === b);
      const old = b === 0 && !before ? START : before && amount(before[3]);
      const text = `Round ${round}: through ${NAMES[a]}s, you get ${amount(length)} ${NAMES[b]}s`;
      say(`${text}${old ? ` instead of ${old}.` : "."}${b === 0 ? " That is more than at the start." : ""}`);
    } else if (path.length) say(`The best ways now lead in a circle: ${loopText(path)}. So this loop pays, and the search is over.`);
    else say("A whole round without any improvement. These are the best amounts, and no loop pays.");
  }

  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
