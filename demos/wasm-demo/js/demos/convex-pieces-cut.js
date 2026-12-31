// One plane moves through a solid, and both sides get a hull. The cut with the lowest cost wins.

import { View, colors, fade } from "../view.js";
import { Solids } from "../solids.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";
import { split } from "../mesh.js";
import { NAMES, SOLIDS, look, share } from "../convex-pieces.js";

export function mount(root, { ConvexLab, dentedSolid }) {
  let on = [];
  const shape = choice(root, "Solid", NAMES, "corner", () => restart());
  const { left, right } = split(root);
  const canvas = stage(left, "A solid, a plane through it, and the hulls on both sides");
  const view = new View(canvas, SOLIDS.corner);
  const solids = new Solids(view);
  const bar = controls(left);
  const axis = bar.select("Cut across", [["0", "x"], ["1", "y"], ["2", "z"]], "0", () => choose());
  const place = bar.slider("Place", { min: 0, max: 1, value: 0, format: (i) => on[i]?.at.toFixed(2) ?? "–" }, () => show());
  iconButton(bar, "target", "Go to the best cut", () => best());
  const say = caption(left);
  const chart = lineChart(right, { title: "Extra volume of both hulls together", x: "Place of the cut", y: "Extra volume", height: 240, format: (v) => `${Math.round(v)} %` });
  const numbers = readouts(right, { extra: "Extra volume", cost: "Cost", least: "Lowest cost" });
  let whole, uncut, cuts, winner;
  let lab = null;
  let halves = [];

  function restart() {
    lab?.free();
    if (whole) solids.free(whole.mesh);
    const mesh = dentedSolid(shape.value);
    lab = new ConvexLab(mesh, 2, 0, 32);
    whole = look(mesh);
    uncut = lab.volumes()[0] / whole.volume - 1;
    const flat = lab.cuts();
    cuts = Array.from({ length: flat.length / 4 }, (_, i) => {
      const [k, at, volume, cost] = flat.subarray(4 * i, 4 * i + 4);
      return { index: i, axis: k, at, extra: Math.max(0, volume / whole.volume - 1), cost: Math.max(0, cost / whole.volume - 1) };
    });
    winner = cuts.reduce((a, b) => (b.cost < a.cost ? b : a));
    Object.assign(view, SOLIDS[shape.value]);
    view.resize();
    best();
  }

  function best() {
    axis.value = String(winner.axis);
    choose(winner);
  }

  function choose(wanted = null) {
    on = cuts.filter((c) => c.axis === Number(axis.value));
    place.input.max = on.length - 1;
    place.value = wanted ? on.indexOf(wanted) : Math.floor(on.length / 2);
    show();
  }

  function show() {
    const cut = on[place.value];
    for (const { mesh } of halves) solids.free(mesh);
    halves = lab.halves(cut.index).map(look);
    numbers.set({ extra: share(cut.extra), cost: share(cut.cost), least: share(winner.cost) });
    const line = (name, color, key, quiet) => ({ name, color, quiet, points: on.map((c) => [c.at, 100 * c[key]]) });
    chart.update({ series: [line("Extra volume", "s1", "extra"), line("Cost", "s2", "cost")], marker: cut.at });
    const saved = uncut - cut.extra;
    if (cut === winner) say(saved > 0.01 ? `The best of all ${cuts.length} cuts. The extra volume goes from ${share(uncut)} to ${share(cut.extra)} at once.` : `The best of all ${cuts.length} cuts. The hulls do not get smaller yet, so the most even cut wins.`);
    else say(saved > 0.01 ? `Without a cut, the extra volume is ${share(uncut)}. This cut brings it to ${share(cut.extra)}.` : "This cut saves nothing. Both hulls together are as large as the one before.");
    view.dirty = true;
  }

  function draw() {
    const { axis: k, at } = on[place.value];
    const [u, v] = [(k + 1) % 3, (k + 2) % 3];
    const range = (a) => [Math.min(...whole.points.map((p) => p[a])) - 0.1, Math.max(...whole.points.map((p) => p[a])) + 0.1];
    const [[u0, u1], [v0, v1]] = [range(u), range(v)];
    const corners = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]].map(([a, b]) => {
      const p = [0, 0, 0];
      [p[k], p[u], p[v]] = [at, a, b];
      return p;
    });
    view.clear();
    solids.draw(halves.map(({ mesh }, i) => {
      const shift = [0, 0, 0];
      shift[k] = 0.09 * (i ? 1 : -1);
      return { mesh, place: shift, color: i ? colors.s3 : colors.s1 };
    }));
    view.polygon(corners, { fill: fade(colors.ink, 0.1), stroke: colors.ink, width: 1.5 });
    view.flush();
  }

  restart();
  return {
    redraw() {
      view.dirty = true;
    },
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
