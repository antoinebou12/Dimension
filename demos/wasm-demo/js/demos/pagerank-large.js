// PageRank of a large random web: how fast the changes shrink, and who gets the rank.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { controls, digits, h, legend, readouts, stage } from "../ui.js";

const GOAL = 1e-9;
const LINKS = 8;
const power = (e) => (e === 0 ? "1" : `10${[...String(e)].map((d) => (d === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[d])).join("")}`);
const bytes = (n) => (n >= 1e9 ? `${digits(n / 1e9, 2)} GB` : `${digits(n / 1e6, 2)} MB`);

export function mount(root, { PagerankWeb }) {
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const rounds = new View(stage(left, "The sum of all changes after each round, on a logarithmic scale", "low"), { flat: true });
  legend(left, [["s1", "Sum of all changes"], ["muted", "The limit from the theory"]]);
  const shares = new View(stage(right, "The share of the rank that the most popular pages have", "low"), { flat: true });
  legend(right, [["s1", "This web"], ["muted", "If all pages had the same rank"]]);
  const numbers = readouts(root, { links: "Links", time: "Time for one round", rounds: "Rounds so far", top: "Rank of the top 1%", memory: "Memory for the links", matrix: "As a full matrix" });
  const bar = controls(root);
  const pages = bar.select("Pages", [[1000, "1,000"], [10_000, "10,000"], [100_000, "100,000"], [500_000, "500,000"]], 100_000, () => build());
  const damping = bar.slider("Follows a link", { min: 0.5, max: 0.95, step: 0.05, value: 0.85, format: (v) => `${Math.round(100 * v)}%` }, () => build());
  bar.button("Another web", () => {
    seed += 1;
    build();
  });

  let seed = 1;
  let web = null;
  let changes = [];
  let times = [];
  let curve = [];
  let dirty = true;

  function build() {
    web?.free();
    web = PagerankWeb.random(Number(pages.value), LINKS, seed);
    [changes, times, curve] = [[], [], []];
    const links = web.links;
    const count = Number(pages.value);
    numbers.set({ links: links.toLocaleString("en-US"), memory: bytes(4 * (links + count + 1)), matrix: bytes(8 * count * count), top: "–" });
    dirty = true;
  }

  function round() {
    const start = performance.now();
    changes.push(web.round(damping.value));
    times.push(performance.now() - start);
    dirty = true;
    if (changes.at(-1) > GOAL) return;
    // The share of the first pages, if the pages are sorted by their rank.
    const ranks = web.ranks().sort().reverse();
    let sum = 0;
    const every = Math.max(1, Math.floor(ranks.length / 400));
    curve = [[0, 0]];
    ranks.forEach((rank, i) => {
      sum += rank;
      if ((i + 1) % every === 0) curve.push([(i + 1) / ranks.length, sum]);
      if (i + 1 === Math.round(ranks.length / 100)) numbers.set({ top: `${Math.round(100 * sum)}%` });
    });
  }

  function draw() {
    rounds.clear();
    const most = Math.max(20, changes.length);
    const plot = new Plot(rounds, { x: [0, most], y: [-9, 0], box: [44, 24, -14, -36] });
    plot.axes({ ys: [-9, -6, -3, 0], formatY: power, x: "Round", y: "Change" });
    plot.clip(() => {
      if (changes.length) plot.line([[1, Math.log10(changes[0])], [most, Math.log10(changes[0]) + (most - 1) * Math.log10(damping.value)]], colors.muted, 1.5, [6, 5]);
      plot.line(changes.map((v, i) => [i + 1, Math.log10(v)]), colors.s1, 2.5);
    });
    if (changes.length) plot.dot([changes.length, Math.max(-9, Math.log10(changes.at(-1)))], 5, colors.s1);

    shares.clear();
    const top = new Plot(shares, { x: [0, 1], y: [0, 1], box: [44, 24, -20, -36] });
    top.axes({ xs: [0, 0.25, 0.5, 0.75, 1], ys: [0, 0.25, 0.5, 0.75, 1], formatX: (v) => `${100 * v}%`, formatY: (v) => `${100 * v}%`, x: "Pages, the most popular ones first", y: "Share of all rank" });
    top.line([[0, 0], [1, 1]], colors.muted, 1.5, [6, 5]);
    if (curve.length) {
      top.band(curve.map(([x, y]) => [x, 0, y]), fade(colors.s1, 0.15));
      top.line(curve, colors.s1, 2.5);
    }

    const middle = [...times].sort((a, b) => a - b)[times.length >> 1];
    numbers.set({ time: times.length ? `${digits(middle, 2)} ms` : "–", rounds: changes.length });
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame() {
      // One round in each frame, so that you can see them.
      if (!changes.length || changes.at(-1) > GOAL) round();
      if (dirty || rounds.dirty || shares.dirty) draw();
      dirty = rounds.dirty = shares.dirty = false;
    },
  };
}
