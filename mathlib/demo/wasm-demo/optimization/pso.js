// A particle swarm over a landscape, with the best place of each particle and of all.

import { colors, fade } from "../../demos/js/view.js";
import { groups } from "../../demos/js/fields.js";
import { lineChart } from "../../demos/js/chart.js";
import { caption, choice, controls, h, legend, player } from "../../demos/js/ui.js";
import { Land, PLACES, landOptions } from "./land.js";
import { weightSliders } from "./weights.js";

const STEPS = 60;
const INTERVAL = 0.45;
/** Arrows show this part of the velocity, so that they do not cover the picture. */
const ARROW = 0.5;

export function mount(root, lib) {
  const kind = choice(root, "Landscape", landOptions("eggs", "four", "hills", "banana"), "eggs", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new Land(left, lib, "A landscape with a swarm of particles, their velocities, and the best places that they know");
  legend(left, [["ink", "Particle and its velocity"], ["s3", "Its own best place"], ["s2", "Best place of the swarm"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: INTERVAL, onChange: () => explain() });
  const chart = lineChart(side, { title: "Height of the swarm", x: "Steps", y: "Height", height: 270 });

  const row = controls(root);
  const weights = weightSliders(row, () => change());
  const count = row.slider("Particles", { min: 2, max: 40, value: 16 }, () => change());
  row.button("Throw again", () => {
    seed++;
    steps.restart();
    change();
  });

  let seed = 3;
  let states = [];
  /** From 0 to 1 on the way from the last step to this one. */
  let part = 1;
  let shown = 0;

  function load() {
    map.show(kind.value);
    steps.restart();
    change();
  }

  function change() {
    const { target: [x, y], fit: [wide, high] } = PLACES[kind.value];
    const swarm = new lib.WasmSwarm(map.land, new Float64Array([x - wide, y - high, x + wide, y + high]), count.value, weights.values, seed);
    states = [];
    for (let i = 0; i <= STEPS; i++) {
      if (i) swarm.step();
      states.push({ best: Array.from(swarm.best()), all: groups(swarm.particles(), 8) });
    }
    swarm.free();
    steps.setMax(STEPS);
    explain();
  }

  function explain() {
    map.view.dirty = true;
    if (!states.length) return;
    const now = steps.step;
    part = now === shown + 1 ? 0 : 1;
    shown = now;
    const { best, all } = states[now];
    const mean = states.map((s) => s.all.reduce((sum, p) => sum + p[4], 0) / s.all.length);
    chart.update({ marker: now, series: [
      { name: "Best so far", color: "s2", points: states.map((s, i) => [i, s.best[2]]) },
      { name: "Mean", quiet: true, points: mean.map((v, i) => [i, v]) },
    ] });
    if (now === 0) return say("Every particle starts at a random place with a random velocity. Nobody knows the ground, only the heights where they stand.");
    const before = states[now - 1];
    const better = all.filter((p, i) => p[7] < before.all[i][7]).length;
    const found = best[2] < before.best[2];
    const [x, y] = [0, 1].map((k) => all.reduce((sum, p) => sum + p[k], 0) / all.length);
    const wide = Math.sqrt(all.reduce((sum, p) => sum + (p[0] - x) ** 2 + (p[1] - y) ** 2, 0) / all.length);
    const [, fit] = PLACES[kind.value].fit;
    if (wide < 0.02 * fit) return say("All particles have met at one place. From here on, nothing new happens, also if a lower place exists somewhere else.");
    if (found) return say("One particle found a new best place, and now all others are drawn there too.");
    return say(better ? `${better} of ${all.length} particles found a better place of their own.` : "Nobody found a better place in this step. The particles fly on.");
  }

  function draw() {
    const { view } = map;
    map.ground();
    const now = steps.step;
    const { best, all } = states[now];
    const before = states[Math.max(0, now - 1)].all;
    const t = part * part * (3 - 2 * part);
    all.forEach((p, i) => {
      const at = [0, 1].map((k) => before[i][k] + t * (p[k] - before[i][k]));
      view.line([...at, 0], [p[5], p[6], 0], fade(colors.s3, 0.35), 1, { lift: 2 });
      view.dot([p[5], p[6], 0], 3.5, colors.s3, { lift: 3 });
      const arrow = [ARROW * p[2], ARROW * p[3], 0];
      if (view.flat || view.shape?.covers(at[0] + arrow[0], at[1] + arrow[1])) view.arrow([...at, 0], arrow, fade(colors.ink, 0.55), 1.8, 4);
      view.dot([...at, 0], 5, colors.ink, { lift: 5 });
    });
    star(view, best);
    view.flush();
  }

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (part < 1) {
        part = Math.min(1, part + dt / (0.8 * INTERVAL));
        map.view.dirty = true;
      }
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}

/** The best place of the swarm. */
export function star(view, [x, y], size = 11) {
  const [a, b] = view.project([x, y, 0]);
  view.push(20, (c) => {
    c.beginPath();
    for (let i = 0; i < 10; i++) {
      const r = i % 2 ? 0.45 * size : size;
      c.lineTo(a + r * Math.sin((Math.PI * i) / 5), b - r * Math.cos((Math.PI * i) / 5));
    }
    c.closePath();
    c.strokeStyle = colors.stage;
    c.lineWidth = 4;
    c.lineJoin = "round";
    c.stroke();
    c.fillStyle = colors.s2;
    c.fill();
  });
}
