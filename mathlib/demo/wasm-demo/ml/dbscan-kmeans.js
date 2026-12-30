// The same points for k-means and for DBSCAN, next to each other.

import { View, colors, mix, rgb } from "../../demos/js/view.js";
import { Pixels } from "../../demos/js/pixels.js";
import { caption, choice, controls, h, stage } from "../../demos/js/ui.js";
import { SHAPES } from "./shapes.js";
import { AREA, flat, groupColor } from "./points.js";
import { cross, fields, spot } from "./marks.js";

const EXAMPLES = {
  moons: { name: "Two moons", count: 2, radius: 0.8, needed: 4,
    kmeans: "A center takes everything that is nearest to it, so the border is always straight. It cuts both moons.",
    dbscan: "Each moon is one chain of circles." },
  ring: { name: "Ring and spot", count: 2, radius: 1.1, needed: 4,
    kmeans: "Both groups have the same middle, but two centers never share one.",
    dbscan: "The empty space between ring and spot is wider than the radius." },
  round: { name: "Round spots", count: 3, radius: 0.8, needed: 4,
    kmeans: "Round groups of the same size are what k-means is made for. It needs to know that there are three.",
    dbscan: "Three groups as well, and nobody had to say how many. The radius has to fit instead." },
  density: { name: "Dense and thin", count: 3, radius: 0.45, needed: 5,
    kmeans: "Here k-means is better. It does not care how close the points are to each other.",
    dbscan: "With this radius, the thin group is noise. With a larger one, the two dense groups become one." },
};

export function mount(root, lib) {
  const example = choice(root, "Example", Object.entries(EXAMPLES).map(([id, e]) => [id, e.name]), "moons", () => load());
  const side = (title, label) => {
    const box = h("div", {}, h("h3", {}, title));
    const canvas = stage(box, label);
    const say = caption(box);
    const row = controls(box);
    return { box, say, row, view: new View(canvas, { flat: true, ...AREA }) };
  };
  const left = side("K-means", "The groups that k-means finds, with the area of each center");
  const right = side("DBSCAN", "The groups that DBSCAN finds, with the area that their circles cover");
  root.append(h("div", { class: "pair" }, left.box, right.box));
  const count = left.row.slider("Groups", { min: 1, max: 6, value: 2 }, () => change());
  const radius = right.row.slider("Radius", { min: 0.2, max: 2.5, step: 0.05, value: 0.8, format: (v) => v.toFixed(2) }, () => change());

  let points = [];
  let means = { labels: [], centers: [] };
  let found = { labels: [], core: [] };
  let dirty = true;

  function load() {
    const { count: k, radius: r } = EXAMPLES[example.value];
    points = SHAPES[example.value]();
    [count.value, radius.value] = [k, r];
    change();
  }

  function change() {
    const table = lib.WasmMatrix.fromArray(points.length, 2, Float64Array.from([0, 1].flatMap((c) => points.map((p) => p[c]))));
    const kmeans = new lib.WasmKmeans(table, count.value, 0);
    const centers = kmeans.getCentroids();
    means = { labels: Array.from(kmeans.getLabels()), centers: Array.from({ length: count.value }, (_, i) => [centers.get(i, 0), centers.get(i, 1)]) };
    for (const one of [centers, kmeans, table]) one.free();
    const { needed, count: k, radius: r, kmeans: first, dbscan: second } = EXAMPLES[example.value];
    const steps = new lib.WasmDbscanSteps(flat(points), radius.value, needed);
    found = { labels: Array.from(steps.labels()), core: Array.from(steps.counts(), (n) => n >= needed) };
    steps.free();
    const groups = new Set(found.labels.filter((l) => l >= 0)).size;
    const noise = found.labels.filter((l) => l < 0).length;
    left.say(count.value === k ? first : `k-means always gives as many groups as you ask for, here ${count.value}, whether they exist or not.`);
    right.say(`${groups} ${groups === 1 ? "group" : "groups"}, ${noise} noise. ${radius.value === r ? second : "Another radius, another answer."}`);
    dirty = true;
  }

  function draw() {
    const { view } = left;
    view.clear();
    const [columns, rows] = [Math.round(view.width / 2), Math.round(view.height / 2)];
    const tones = means.centers.map((_, i) => rgb(mix(colors.stage, groupColor(i), 0.17)));
    const [x0, y0] = [view.target[0] - view.width / 2 / view.scale, view.target[1] + view.height / 2 / view.scale];
    const image = new Pixels(columns, rows).paint((i) => {
      const [x, y] = [x0 + (2 * (i % columns)) / view.scale, y0 - (2 * Math.floor(i / columns)) / view.scale];
      const far = means.centers.map((c) => (c[0] - x) ** 2 + (c[1] - y) ** 2);
      return tones[far.indexOf(Math.min(...far))];
    });
    view.push(-100, (c) => image.draw(c, 0, 0, view.width, view.height, { smooth: true }));
    points.forEach((p, i) => spot(view, [...p, 0], groupColor(means.labels[i]), { radius: 4.5 }));
    means.centers.forEach((p, i) => spot(view, [...p, 0], groupColor(i), { radius: 9, chosen: true, lift: 40 }));
    view.flush();

    const other = right.view;
    other.clear();
    const groups = [...new Set(found.labels.filter((l) => l >= 0))];
    fields(other, groups.map((g) => [groupColor(g), points.filter((_, i) => found.labels[i] === g && found.core[i])]), radius.value);
    points.forEach((p, i) => {
      if (found.labels[i] < 0) cross(other, [...p, 0], colors["ink-2"]);
      else spot(other, [...p, 0], groupColor(found.labels[i]), { radius: found.core[i] ? 4.5 : 3.4 });
    });
    other.flush();
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || left.view.dirty || right.view.dirty) draw();
      dirty = left.view.dirty = right.view.dirty = false;
    },
  };
}
