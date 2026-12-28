// Two shops with different odds for one game, and stakes that pay the same in every case.

import { colors, fade } from "../view.js";
import { box, letters, setHeight, sheet, stroke } from "../flat.js";
import { caption, controls, digits, h, readouts } from "../ui.js";

const RESULTS = [["Red wins", "s2"], ["Draw", "s3"], ["Blue wins", "s1"]];
const SHOPS = ["Shop 1", "Shop 2"];
const COUNT = RESULTS.length;
const START = [2.3, 3.3, 3.1, 1.95, 3.6, 4.1];

export function mount(root, { arbitrageStakes }) {
  const view = sheet(root, "One bar for each shop and one for the best odds of both. A bar that ends before 100% leaves a sure gain.");
  const say = caption(root);
  const inputs = [];
  const rows = SHOPS.map((shop, i) => h("tr", {}, h("th", { scope: "row" }, shop),
    ...RESULTS.map(([result], j) => {
      const shown = h("output");
      const input = h("input", { type: "range", min: 1.05, max: 8, step: 0.05, value: START[i * COUNT + j], "aria-label": `${shop} pays for ${result}`, oninput: () => change() });
      inputs.push({ input, shown });
      return h("td", {}, shown, input);
    })));
  root.append(h("table", { class: "chances" },
    h("thead", {}, h("tr", {}, h("th", {}, "Pays for 1 staked"), ...RESULTS.map(([name, color]) => h("th", { scope: "col" }, h("i", { class: "key", style: `background: var(--${color})` }), name.replace(" wins", ""))))),
    h("tbody", {}, ...rows)));
  const bar = controls(root);
  const total = bar.slider("Money for all stakes", { min: 10, max: 1000, step: 10, value: 100 }, () => change());
  const out = readouts(root, { back: "Comes back in every case", profit: "Sure gain" });
  const table = h("tbody");
  root.append(h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["Result", "Where", "Stake", "Pays"].map((name) => h("th", { scope: "col" }, name)))), table));

  let bars = [];
  let dirty = true;

  function change() {
    const odds = inputs.map(({ input, shown }) => {
      shown.textContent = Number(input.value).toFixed(2);
      return Number(input.value);
    });
    const both = arbitrageStakes(Float64Array.from(odds), COUNT);
    const alone = SHOPS.map((_, i) => arbitrageStakes(Float64Array.from(odds.slice(i * COUNT, (i + 1) * COUNT)), COUNT));
    // A stake of 1/odds on each result pays exactly 1.
    bars = [...SHOPS.map((shop, i) => [`${shop} alone`, alone[i]]), ["Best of both", both]]
      .map(([name, all]) => ({ name, parts: [...all.slice(1, 1 + COUNT)].map((share) => share / all[0]) }));
    const [back] = both;
    const money = total.value;
    out.set({ back: digits(money * back, 4), profit: digits(Number((money * (back - 1)).toFixed(6)), 3).replace("-", "−") });
    table.replaceChildren(...RESULTS.map(([name, color], j) => {
      const [stake, shop] = [money * both[1 + j], both[1 + COUNT + j]];
      return h("tr", {}, h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name),
        h("td", {}, SHOPS[shop]), h("td", { "data-value": `stake-${j}` }, stake.toFixed(2)), h("td", { "data-value": `pays-${j}` }, (stake * odds[shop * COUNT + j]).toFixed(2)));
    }));
    say(back > 1.000001
      ? "With the best odds of both shops, the three stakes cost less than what comes back. The result of the game does not matter."
      : "The three stakes cost at least as much as what comes back, so there is no sure gain.");
    dirty = true;
  }

  function draw() {
    const small = view.width < 500;
    const [line, tall, top] = [small ? 58 : 46, 26, 34];
    setHeight(view, top + line * bars.length + 12);
    view.clear();
    const c = view.context;
    const left = small ? 14 : 120;
    const sums = bars.map(({ parts }) => parts.reduce((a, b) => a + b));
    const right = view.width - 58;
    const scale = (right - left) / Math.max(1.1, ...sums);
    const goal = left + scale;
    bars.forEach(({ name, parts }, i) => {
      const y = top + i * line + (small ? 18 : 0);
      if (small) letters(c, name, left, y - 11, { align: "left", size: 12, color: colors.muted });
      else letters(c, name, left - 12, y + tall / 2, { align: "right", color: colors.muted });
      let x = left;
      parts.forEach((part, j) => {
        const color = colors[RESULTS[j][1]];
        box(c, x + 1, y, part * scale - 2, tall, { fill: fade(color, 0.3), stroke: color });
        if (part * scale > 40) letters(c, `${(100 * part).toFixed(1)}`, x + (part * scale) / 2, y + tall / 2, { size: 12 });
        x += part * scale;
      });
      if (x < goal) box(c, x + 1, y, goal - x - 2, tall, { fill: fade(colors.good, 0.35) });
      letters(c, `${(100 * sums[i]).toFixed(1)}%`, Math.max(x, goal) + 8, y + tall / 2, { align: "left", color: sums[i] < 1 ? colors.good : colors.ink });
    });
    stroke(c, [[goal, 24], [goal, view.height - 8]], colors.ink, 1.5, { dash: [6, 5] });
    letters(c, "100%: you get this back", goal, 13, { size: 12, align: "right", color: colors.muted });
  }

  change();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
