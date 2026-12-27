// A moving point and a moving edge. The area of their triangle tells when they are in line.

import { View, colors, draggable, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, digits, h, player, readouts, stage } from "../ui.js";

/** Start and end of the point and of both ends of the edge. */
const EXAMPLES = {
  hit: ["A hit", [-1.6, 0.9, 1.5, -0.3, -0.2, -0.9, 0.5, -0.8, 0.3, 0.8, 0.9, 0.7]],
  miss: ["In line, but beside it", [-1.6, 1.1, 1.6, 0.9, -0.1, -1, 0.1, -0.9, 0, 0.3, 0.2, 0.4]],
  twice: ["In line twice", [-1.3, 0.6, 1.1, -0.6, 0.9, 0.5, 0.9, -0.4, -0.3, 0.6, -0.4, -0.7]],
};
const NAMES = ["Point", "Edge", "Edge"];

export function mount(root, { ccdHit, ccdEquation }) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, [name]]) => [id, name]), "hit", (id) => {
    ways = [...EXAMPLES[id][1]];
    times.restart();
    solve();
  });
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "A point and an edge with their ways. Drag their starts and ends.");
  const chart = lineChart(right, { title: "Area of the triangle", x: "Time", y: "Area", height: 200 });
  const numbers = readouts(right, { roots: "In line at", hit: "They touch at", along: "Place on the edge" });
  const times = player(root, { label: "Percent of the step", interval: 0.03, onChange: () => (dirty = true) });
  const say = caption(root);
  const view = new View(canvas, { flat: true, fit: [2, 1.35] });
  let ways = [...EXAMPLES[example.value][1]];
  let hit = [];
  let dirty = true;

  const place = (k, end) => [ways[4 * k + 2 * end], ways[4 * k + 2 * end + 1], 0];
  const at = (k, t) => [0, 1].map((i) => ways[4 * k + i] + t * (ways[4 * k + 2 + i] - ways[4 * k + i])).concat(0);

  function solve() {
    const flat = Float64Array.from(ways);
    const [c2, c1, c0] = ccdEquation(flat);
    // The equation gives twice the area.
    const points = Array.from({ length: 101 }, (_, i) => [i / 100, 0.5 * ((c2 * (i / 100) + c1) * (i / 100) + c0)]);
    chart.update({ series: [{ name: "Area", color: "s2", points }, { name: "Zero", color: "muted", points: [[0, 0], [1, 0]], quiet: true }] });
    hit = Array.from(ccdHit(flat));
    const root2 = c1 * c1 - 4 * c2 * c0;
    const both = Math.abs(c2) < 1e-12 ? [-c0 / c1] : root2 < 0 ? [] : [-1, 1].map((s) => (-c1 + s * Math.sqrt(root2)) / (2 * c2)).sort((a, b) => a - b);
    const inside = both.filter((t) => t >= 0 && t <= 1);
    numbers.set({
      roots: inside.length ? inside.map((t) => digits(t, 2)).join(" and ") : "never",
      hit: hit.length ? digits(hit[0], 2) : "never",
      along: hit.length ? `${Math.round(100 * hit[1])} %` : "–",
    });
    say(hit.length ? `At ${digits(hit[0], 2)} of the step, the triangle is flat and the point is on the edge. That is the hit${inside.length > 1 && inside[0] < hit[0] - 1e-6 ? ", and the time before was a false alarm" : ""}.`
      : inside.length ? "The triangle gets flat, but at that moment the point is on the line beside the edge. So nothing touches."
        : "The triangle never gets flat, so nothing touches.");
    times.setMax(100);
    dirty = true;
  }

  draggable(view, () => [0, 1, 2].flatMap((k) => [0, 1].map((end) => ({
    at: place(k, end),
    reach: 26,
    move: ([x, y]) => {
      ways[4 * k + 2 * end] = Math.max(-1.9, Math.min(1.9, x));
      ways[4 * k + 2 * end + 1] = Math.max(-1.25, Math.min(1.25, y));
      example.value = "";
      solve();
    },
  }))));

  function draw() {
    const t = times.step / 100;
    const now = [0, 1, 2].map((k) => at(k, t));
    view.clear();
    for (const end of [0, 1]) view.line(place(1, end), place(2, end), fade(colors.s1, 0.35), 2.5, { lift: -3 });
    [0, 1, 2].forEach((k) => {
      const color = k ? colors.s1 : colors.s2;
      view.line(place(k, 0), place(k, 1), color, 1.5, { dash: [5, 5], lift: -2 });
      view.dot(place(k, 0), 5, fade(color, 0.6), { lift: -1 });
      view.arrow(at(k, 0.94), place(k, 1).map((x, i) => x - at(k, 0.94)[i]), color, 2);
    });
    view.text(place(0, 0), `${NAMES[0]} at the start`, { align: "left", dy: -10, dx: -12 });
    view.polygon(now, { fill: fade(colors.muted, 0.22), lift: -4 });
    view.line(now[1], now[2], colors.s1, 5);
    view.dot(now[0], 7, colors.s2, { lift: 5 });
    if (hit.length) {
      const touch = at(0, hit[0]);
      view.dot(touch, 11, fade(colors.good, 0.35), { ring: false, lift: 3 });
      view.dot(touch, 4, colors.good, { lift: 6 });
      view.text(touch, "Hit", { dx: 12, dy: 18, color: colors.good });
    }
    view.flush();
    chart.update({ marker: t });
  }

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      times.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
