// A population of backpacks. Each row is one member, and each column one item.

import { colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { box, letters, sheet } from "../flat.js";
import { caption, choice, controls, legend, readouts } from "../ui.js";
import { MIXING, backpackItems } from "../backpack.js";

/** Pixels at the left for names, and at the right for the values. */
const [LEFT, RIGHT] = [52, 74];

export function mount(root, wasm) {
  const { GeneticBackpack } = wasm;
  const mixing = choice(root, "How to mix two parents", MIXING, "coins", () => (dirty = true));
  const picture = sheet(root, "All members of the population, with the items that each one packs", "tall");
  legend(root, [["s1", "Packed"], ["s2", "Packed, but the backpack is too heavy"], ["s3", "Best choice of all"]]);
  const chart = sheet(root, "Value of the best and of the average backpack over the generations", "low");
  const say = caption(root);
  const row = controls(root);
  const speed = row.slider("Generations per second", { min: 0, max: 30, value: 4, format: (v) => (v ? String(v) : "paused") });
  row.button("One generation", () => {
    speed.value = 0;
    next();
  });
  row.button("Start again", () => restart());
  row.button("Other items", () => {
    seed += 1;
    load();
  });
  const rules = controls(root);
  const mutation = rules.slider("Chance to flip an item", { min: 0, max: 0.2, step: 0.005, value: 0.02, format: (v) => `${(100 * v).toFixed(1)}%` });
  const rivals = rules.slider("Rivals in each contest", { min: 1, max: 12, value: 3 });
  const members = rules.slider("Members", { min: 10, max: 120, step: 5, value: 60 }, () => restart());
  const count = rules.slider("Items", { min: 10, max: 60, step: 5, value: 40 }, () => load());
  const mixed = rules.toggle("Mix two parents", true);
  const out = readouts(root, { generation: "Generation", best: "Best backpack", exact: "Best of all", same: "Items on which all agree" });

  let seed = 3;
  let bag = null;
  let goods;
  let genes = [];
  let scores = [];
  let history = [];
  let part = 0;
  let dirty = true;

  function load() {
    goods = backpackItems(wasm, count.value, seed);
    restart();
  }

  function restart() {
    bag?.free();
    bag = new GeneticBackpack(goods.flat, goods.limit, members.value, seed);
    [history, part] = [[], 0];
    look();
  }

  function look() {
    genes = bag.genes();
    scores = bag.scores();
    // A backpack that is too heavy is worth nothing.
    history.push([scores.reduce((sum, v) => sum + Math.max(0, v), 0) / scores.length, Math.max(0, scores[0])]);
    if (history.length > 100_000) history = [history.at(-1)];
    dirty = true;
  }

  function next() {
    bag.next(mixing.value, mixed.checked ? 0.9 : 0, mutation.value, rivals.value, 1);
    look();
  }

  const agreed = () => {
    const [n, all] = [count.value, scores.length];
    let same = 0;
    for (let item = 0; item < n; item++) {
      let packed = 0;
      for (let member = 0; member < all; member++) packed += genes[member * n + item];
      same += packed === 0 || packed === all;
    }
    return same;
  };

  function drawPicture() {
    const { context: c, width, height } = picture;
    picture.clear();
    const n = count.value;
    const wide = (width - LEFT - RIGHT) / n;
    const [top, bottom] = [40, height - 34];
    const high = (bottom - top) / scores.length;
    const gap = Math.min(1, 0.15 * wide);
    letters(c, "Best value per weight first", LEFT, 14, { align: "left", size: 12, weight: 400, color: colors.muted });
    letters(c, "Value", width - RIGHT + 8, 14, { align: "left", size: 12, weight: 400, color: colors.muted });
    letters(c, "best", LEFT - 8, top + 8, { align: "right", size: 12, weight: 400, color: colors.muted });
    letters(c, "worst", LEFT - 8, bottom - 8, { align: "right", size: 12, weight: 400, color: colors.muted });
    const longest = Math.max(1, bag.exactValue);
    scores.forEach((score, member) => {
      const y = top + member * high;
      c.fillStyle = score < 0 ? colors.s2 : colors.s1;
      for (let item = 0; item < n; item++) {
        if (genes[member * n + item]) c.fillRect(LEFT + item * wide + gap / 2, y, wide - gap, Math.max(1, high - (high > 4 ? 1 : 0)));
      }
      if (score > 0) {
        c.fillStyle = fade(colors.s1, 0.55);
        c.fillRect(width - RIGHT + 8, y, ((RIGHT - 16) * score) / longest, Math.max(1, high - (high > 4 ? 1 : 0)));
      }
    });
    c.strokeStyle = colors.line;
    c.strokeRect(LEFT - 0.5, top - 2.5, n * wide + 1, bottom - top + 4);
    bag.exact().forEach((packed, item) => {
      if (packed) box(c, LEFT + item * wide + gap / 2, bottom + 10, wide - gap, 14, { fill: colors.s3, radius: 2 });
    });
    letters(c, "exact", LEFT - 8, bottom + 17, { align: "right", size: 12, color: colors.s3 });
    letters(c, String(bag.exactValue), width - RIGHT + 8, bottom + 17, { align: "left", size: 12, color: colors.s3 });
  }

  function drawChart() {
    chart.clear();
    const exact = bag.exactValue;
    const plot = new Plot(chart, { x: [0, Math.max(60, history.length - 1)], y: [0, 1.12 * exact], box: [48, 24, -14, -40] });
    plot.axes({ x: "Generations", y: "Value" });
    const every = Math.ceil(history.length / 800);
    const line = (k) => history.map((all, i) => [i, all[k]]).filter((_, i) => i % every === 0 || i === history.length - 1);
    plot.line([[0, exact], [plot.x[1], exact]], colors.s3, 2, [6, 5]);
    plot.line(line(0), colors.s2, 2);
    plot.line(line(1), colors.s1, 2.5);
    plot.label(plot.right - 4, plot.bottom - 44, "Best member", { align: "right", color: colors.s1 });
    plot.label(plot.right - 4, plot.bottom - 26, "Average", { align: "right", color: colors.s2 });
    plot.label(plot.right - 4, plot.bottom - 8, "Best of all", { align: "right", color: colors.s3 });
  }

  function sentence(same) {
    const n = count.value;
    if (history.length < 3) return "The first members pack at random. Many backpacks are too heavy, and the others are poor.";
    if (scores[0] >= bag.exactValue) return "The best member is the best choice of all.";
    if (same === n) return "All members are equal, so mixing changes nothing any more. Without flips, this is the end.";
    if (mutation.value > 0.1) return "So many flips destroy good backpacks as fast as they appear.";
    if (rivals.value === 1) return "With a single rival, there is no contest. Good and bad members have equally many children.";
    if (same > 0.4 * n) return "On many items, all members agree. New ideas now come mostly from flips.";
    return "Good members have more children. What they have in common spreads and forms stripes.";
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      part += dt * speed.value;
      for (let i = 0; i < Math.min(6, Math.floor(part)); i++) next();
      if (part >= 1) part %= 1;
      if (!(dirty || picture.dirty || chart.dirty)) return;
      drawPicture();
      drawChart();
      const same = agreed();
      out.set({ generation: history.length - 1, best: scores[0] < 0 ? "too heavy" : scores[0], exact: bag.exactValue, same: `${same} of ${count.value}` });
      say(sentence(same));
      dirty = picture.dirty = chart.dirty = false;
    },
  };
}
