// A colony looks for a short round trip. Its memory is the scent on the roads.

import { View, colors, draggable, fade } from "../view.js";
import { Plot } from "../plot.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { clickable } from "../surface.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";

const MAPS = [["random", "Random"], ["groups", "Four towns"], ["circle", "Circle"]];
const MOST = 80;
/** Roads with a similar amount of scent are drawn together. */
const SHADES = 12;
/** Up to this many rounds per second, the ants themselves are shown. */
const WALKING = 4;

export function mount(root, { AntColony, annealingBest, annealingCities }) {
  const map = choice(root, "Map", MAPS, "random", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const views = ["Scent on the roads", "Shortest tour so far"].map((name) => {
    const side = h("div");
    split.append(side);
    side.append(h("h3", {}, name));
    return new View(stage(side, `${name}, on a map with cities`), { flat: true, target: [0.5, 0.5, 0], fit: [0.5, 0.5] });
  });
  const chart = new View(stage(root, "Length of the tours over the rounds", "low"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const speed = row.slider("Rounds per second", { min: 0, max: 60, value: 3, format: (v) => (v ? String(v) : "paused") });
  row.button("One round", () => {
    speed.value = 0;
    round();
  });
  row.button("Start again", () => restart());
  const count = row.slider("Cities", { min: 4, max: MOST, value: 40 }, () => load());
  row.button("Other cities", () => {
    seed += 1;
    load();
  });
  const ants = row.slider("Ants", { min: 1, max: 100, value: 40 }, () => restart());
  const rules = controls(root);
  const scent = rules.slider("Power of the scent α", { min: 0, max: 4, step: 0.25, value: 1 }, () => habits());
  const nearness = rules.slider("Power of the nearness β", { min: 0, max: 8, step: 0.5, value: 4 }, () => habits());
  const fading = rules.slider("Scent lost per round ρ", { min: 0, max: 0.9, step: 0.05, value: 0.2, format: (v) => `${Math.round(100 * v)}%` }, () => habits());
  const everyone = rules.toggle("Every ant marks its tour, not only the best", false, () => habits());
  const out = readouts(root, { rounds: "Rounds", now: "Average tour of this round", best: "Shortest so far", exact: "Best of all tours" });

  let seed = 1;
  let cities = [];
  let colony = null;
  let exact = NaN;
  /** Average and shortest length after each round. */
  let history = [];
  /** Part of a round, from 0 to 1. */
  let part = 0;
  let dirty = true;

  const habits = () => {
    colony.setHabits(scent.value, nearness.value, fading.value, everyone.checked);
    dirty = true;
  };

  function load() {
    cities = groups(annealingCities(map.value, count.value, seed), 2);
    restart();
  }

  function restart() {
    colony?.free();
    const flat = Float64Array.from(cities.flat());
    colony = new AntColony(flat, ants.value, seed);
    exact = annealingBest(flat);
    [history, part] = [[], 0];
    habits();
  }

  function round() {
    colony.round();
    const lengths = colony.lengths();
    history.push([lengths.reduce((a, b) => a + b, 0) / lengths.length, colony.bestLength]);
    if (history.length > 100_000) history = [];
    dirty = true;
  }

  function drawScent(view) {
    const all = colony.scent();
    const strongest = all.reduce((a, b) => Math.max(a, b), 1e-300);
    const shades = Array.from({ length: SHADES }, () => []);
    cities.forEach(([x0, y0], a) => cities.slice(0, a).forEach(([x1, y1], b) => {
      const strength = all[a * cities.length + b] / strongest;
      const shade = Math.min(SHADES - 1, Math.floor(strength * SHADES));
      // Without any round, all roads smell the same.
      if (shade || !history.length) shades[shade].push([x0, y0, x1, y1]);
    }));
    shades.forEach((pieces, shade) => {
      const t = (shade + 1) / SHADES;
      if (pieces.length) strokePieces(view, pieces, fade(colors.s1, history.length ? 0.1 + 0.75 * t : 0.08), history.length ? 0.6 + 5 * t : 1, { lift: t });
    });
  }

  /** The ants of the last round on their tours. */
  function drawAnts(view) {
    const [tours, n] = [colony.tours(), cities.length];
    for (let ant = 0; ant < Math.min(60, tours.length / n); ant++) {
      const at = part * n;
      const step = Math.min(n - 1, Math.floor(at));
      const [a, b] = [step, (step + 1) % n].map((i) => cities[tours[ant * n + i]]);
      const t = Math.min(1, at - step);
      view.dot([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 0], 2.5, colors.s2, { ring: false, lift: 4 });
    }
  }

  function sentence() {
    if (!history.length) return "No road is marked yet. In the first round, the ants only look at the distances.";
    if (cities.length < 4) return "With so few cities, there is only one tour.";
    if (!scent.value) return "The ants ignore the scent, so no round learns from the one before.";
    const [average, best] = history.at(-1);
    if (!Number.isNaN(exact) && best < exact * (1 + 1e-9)) return "The shortest tour so far is the best of all tours.";
    if (average > 1.15 * best) return "The ants still try many different roads. The scent slowly gathers on roads of short tours.";
    if (average > 1.01 * best) return "Most ants follow the strong trail and leave it only here and there. Some of these detours are shorter, and then the trail moves.";
    return "All ants walk almost the same tour now, so there is little left to discover.";
  }

  function draw() {
    const [left, right] = views;
    left.clear();
    drawScent(left);
    if (history.length && speed.value && speed.value <= WALKING) drawAnts(left);
    right.clear();
    const order = colony.best();
    if (history.length && order.length > 1) strokePath(right, [...order, order[0]].map((i) => cities[i]), colors.s1, 2.5, { lift: 1 });
    views.forEach((view) => {
      cities.forEach((city) => view.dot([...city, 0], 4.5, colors.ink, { lift: 3 }));
      view.flush();
    });

    chart.clear();
    const rounds = Math.max(50, history.length);
    const lengths = history.flat();
    const low = Number.isNaN(exact) ? Math.min(...lengths.slice(-2), history.at(-1)?.[1] ?? 1) : exact;
    const top = Math.max(1.35 * low, ...lengths.slice(0, 2));
    const plot = new Plot(chart, { x: [0, rounds], y: [0.94 * low, top], box: [48, 24, -14, -40] });
    plot.axes({ x: "Rounds", y: "Length" });
    // A long history has more rounds than the picture has pixels.
    const every = Math.ceil(history.length / 800);
    const line = (k) => history.map((all, i) => [i + 1, all[k]]).filter((_, i) => i % every === 0 || i === history.length - 1);
    plot.clip(() => {
      plot.line(line(0), colors.s2, 2);
      plot.line(line(1), colors.s1, 2.5);
      if (!Number.isNaN(exact)) plot.line([[0, exact], [rounds, exact]], colors.s3, 2, [6, 5]);
    });
    plot.label(plot.right - 4, plot.top + 12, "Average of the round", { align: "right", color: colors.s2 });
    plot.label(plot.right - 4, plot.top + 30, "Shortest so far", { align: "right", color: colors.s1 });
    if (!Number.isNaN(exact)) plot.label(plot.right - 4, plot.py(exact) + 13, "Best of all tours", { align: "right", color: colors.s3 });
    out.set({
      rounds: history.length,
      now: history.length ? history.at(-1)[0].toFixed(3) : "–",
      best: history.length ? history.at(-1)[1].toFixed(3) : "–",
      exact: Number.isNaN(exact) ? "unknown" : digits(exact, 4),
    });
    say(sentence());
  }

  views.forEach((view) => {
    draggable(view, () => cities.map(([x, y], i) => ({
      at: [x, y, 0],
      reach: 16,
      move: ([a, b]) => {
        cities[i] = [a, b].map((v) => Math.max(0.02, Math.min(0.98, v)));
        colony.moveCity(i, ...cities[i]);
        exact = annealingBest(Float64Array.from(cities.flat()));
        if (history.length) history.at(-1)[1] = colony.bestLength;
        dirty = true;
      },
    })));
    clickable(view, (event) => {
      const [x, y] = view.unproject(event);
      if (cities.length >= MOST || Math.min(x, y) < 0 || Math.max(x, y) > 1) return;
      cities.push([x, y]);
      count.value = cities.length;
      restart();
    });
  });
  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      part += dt * speed.value;
      // A slow device skips rounds instead of falling behind.
      for (let i = 0; i < Math.min(6, Math.floor(part)); i++) round();
      if (part >= 1) part %= 1;
      const walking = speed.value > 0 && speed.value <= WALKING && history.length > 0;
      if (walking || dirty || views.some((view) => view.dirty) || chart.dirty) draw();
      dirty = chart.dirty = false;
      views.forEach((view) => (view.dirty = false));
    },
  };
}
