// The cheapest net that connects all points, link by link, and the groups that it finds.

import { colors, draggable, fade, View } from "../view.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { groups } from "../flat.js";
import { groupColors } from "../clusters.js";

const [W, H] = [12, 7];

/** Three loose groups of points, always the same for one seed. */
function scatter(seed) {
  let state = seed;
  const chance = () => ((state = (state * 48271) % 2147483647) / 2147483647);
  for (let i = 0; i < 10; i++) chance();
  const middles = [[2.6, 2.2], [9.2, 1.9], [6.4, 5.2]].map(([x, y]) => [x + chance() - 0.5, y + chance() - 0.5]);
  const points = [];
  while (points.length < 30) {
    const [x, y] = middles[points.length % 3];
    const p = [x + 4 * (chance() - 0.5), y + 3 * (chance() - 0.5)];
    if (points.every((q) => Math.hypot(p[0] - q[0], p[1] - q[1]) > 0.55)) points.push(p);
  }
  return points;
}

export function mount(root, { CheapestNet }) {
  const method = choice(root, "Method", [["kruskal", "Kruskal"], ["prim", "Prim"]], "kruskal", () => {
    steps.restart();
    build();
  });
  const canvas = stage(root, "Points in a plane, and the net that connects them. Drag a point.", "tall");
  const steps = player(root, { label: "Link", interval: 0.16, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { cost: "Cost of the net", links: "Links in the net", groups: "Separate parts" });
  const bar = controls(root);
  const parts = bar.slider("Cut into groups", { min: 1, max: 5, value: 1 }, () => {
    steps.go(net.length);
    dirty = true;
  });
  bar.button("Other points", () => {
    seed += 1;
    points = scatter(seed);
    steps.restart();
    build();
  });
  legend(root, [["s1", "Link in the net"], ["s2", "Link that is looked at now"], ["bad", "Not taken, because it would close a circle"]]);
  const view = new View(canvas, { flat: true, target: [W / 2, H / 2, 0], fit: [W / 2 + 0.1, H / 2 + 0.1] });
  let seed = 1;
  let points = scatter(seed);
  let net = [];
  let owners = [];
  let dirty = true;

  function build() {
    const all = new CheapestNet(Float64Array.from(points.flat()));
    net = groups(method.value === "kruskal" ? all.kruskal() : all.prim(0), 4);
    owners = [1, 2, 3, 4, 5].map((count) => all.clusters(count));
    all.free();
    steps.setMax(net.length);
    dirty = true;
  }

  draggable(view, () => points.map((p, i) => ({
    at: [...p, 0],
    reach: 26,
    move([x, y]) {
      points[i] = [Math.max(0.2, Math.min(W - 0.2, x)), Math.max(0.2, Math.min(H - 0.2, y))];
      build();
      steps.go(net.length);
    },
  })));

  function describe(taken, done) {
    if (done && parts.value > 1) return `Without the ${parts.value === 2 ? "longest link" : `${parts.value - 1} longest links`}, the net falls into ${parts.value} groups. No other cut leaves more space between two groups.`;
    if (done) return "All points are connected. No other net needs less cable in total.";
    if (!steps.step) return "Press Play.";
    const [, , , takes] = net[steps.step - 1];
    if (method.value === "prim") return "Prim starts at one point, and always takes the shortest link from the net to a point outside.";
    return takes ? "Kruskal goes through all links from short to long. This one connects two parts, so it is taken." : "These two points are already connected. This link would close a circle, so it is not taken.";
  }

  function draw() {
    const { step } = steps;
    const done = step >= net.length;
    const seen = net.slice(0, step);
    const taken = seen.filter(([, , , takes]) => takes);
    const cut = done ? new Set([...taken].sort((a, b) => b[2] - a[2]).slice(0, parts.value - 1)) : new Set();
    const palette = groupColors();
    const owner = owners[parts.value - 1];
    const colorOf = (i) => (done && parts.value > 1 ? palette[owner[i]] : colors.s1);
    const at = (i) => [...points[i], 0];
    view.clear();
    for (const link of taken) {
      const [a, b] = link;
      if (cut.has(link)) view.line(at(a), at(b), fade(colors.ink, 0.35), 1.5, { dash: [3, 6] });
      else view.line(at(a), at(b), colorOf(a), 3);
    }
    if (!done && step) {
      const [a, b, , takes] = seen.at(-1);
      view.line(at(a), at(b), takes ? colors.s2 : colors.bad, takes ? 5 : 2.5, takes ? {} : { dash: [6, 6] });
    }
    const reached = new Set(method.value === "prim" ? [0, ...taken.flatMap(([a, b]) => [a, b])] : []);
    points.forEach((_, i) => view.dot(at(i), 6, done && parts.value > 1 ? colorOf(i) : reached.has(i) ? colors.s1 : colors.ink, { lift: 1 }));
    view.flush();
    const links = taken.length - cut.size;
    numbers.set({ cost: digits(taken.filter((link) => !cut.has(link)).reduce((sum, link) => sum + link[2], 0)), links, groups: points.length - links });
    say(describe(taken, done));
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
