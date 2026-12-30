// One step of one particle, as the sum of three arrows, and all places where it could end.

import { colors, draggable, fade } from "../../demos/js/view.js";
import { groups } from "../../demos/js/fields.js";
import { caption, controls, h, legend, player } from "../../demos/js/ui.js";
import { Land } from "./land.js";
import { star } from "./pso.js";
import { weightSliders } from "./weights.js";

const CLOUD = 500;
/** Four numbers from 0 to 1 that look random, but are the same after a reload. */
const spread = (i) => [1, 2, 3, 4].map((k) => (43758.5 * Math.abs(Math.sin(12.9898 * (i + 1) + 78.233 * k))) % 1);
const TEXTS = [
  "The particle flew here with its last velocity. Where does it go next? Drag the four points.",
  "First part, keep going: a share of the last velocity.",
  "Second part, its own memory: a pull towards the best place that it has seen. The strength is random for each direction, so the pull ends anywhere in the green box.",
  "Third part, the others: a pull towards the best place of the swarm, with other random numbers. It ends anywhere in the orange box.",
  "The three arrows together are the new velocity, and their end is the new place. With other random numbers, it is one of the small dots.",
];

export function mount(root, lib) {
  const box = h("div");
  root.append(box);
  const map = new Land(box, lib, "One particle on a landscape, with the three arrows that make its next step", "tall");
  legend(box, [["s1", "Keep going"], ["s3", "Own best place"], ["s2", "Best place of the swarm"], ["ink", "New velocity"]]);
  const say = caption(box);
  const steps = player(box, { label: "Part", interval: 1.8, onChange: (step) => {
    say(TEXTS[step]);
    map.view.dirty = true;
  } });
  const row = controls(root);
  const weights = weightSliders(row, () => change());
  row.button("Other random numbers", () => {
    dice++;
    change();
  });

  let dice = 5;
  const places = { now: [-1.7, -0.75], tip: [-0.75, -1.1], own: [-0.95, 0.45], swarm: [0.9, 0.75] };
  let cloud = [];
  let result = null;

  function change() {
    const { now, tip, own, swarm } = places;
    const particle = new Float64Array([...now, tip[0] - now[0], tip[1] - now[1], ...own, ...swarm]);
    const run = (random) => groups(lib.particleSteps(particle, weights.values, Float64Array.from(random)), 8);
    [result] = run(spread(dice));
    cloud = run(Array.from({ length: CLOUD }, (_, i) => spread(i)).flat());
    map.view.dirty = true;
  }

  function draw() {
    const { view } = map;
    map.ground();
    const { now, tip, own, swarm } = places;
    const [x, y, ...parts] = result;
    const [keep, mine, ours] = [parts.slice(0, 2), parts.slice(2, 4), parts.slice(4, 6)];
    const plus = (a, b) => a.map((v, i) => v + b[i]);
    const first = plus(now, keep);
    const second = plus(first, mine);
    const step = steps.step;
    const on = (p) => view.flat || view.shape?.covers(...p);
    if (step >= 4) for (const [a, b] of cloud) if (on([a, b])) view.dot([a, b, 0], 1.8, fade(colors.ink, 0.45), { ring: false, lift: 1 });
    const pulls = (from, goal, weight, color) => {
      const [w, k] = goal.map((v, i) => weight * (v - now[i]));
      view.polygon([[0, 0], [w, 0], [w, k], [0, k]].map(([a, b]) => [from[0] + a, from[1] + b, 0]), { fill: fade(color, 0.16), stroke: fade(color, 0.7), width: 1.2, lift: 2 });
    };
    const [, c1, c2] = weights.values;
    if (step === 2) pulls(first, own, c1, colors.s3);
    if (step === 3) pulls(second, swarm, c2, colors.s2);
    view.line([...now, 0], [...own, 0], fade(colors.s3, 0.6), 1.2, { dash: [3, 5], lift: 2 });
    view.line([...now, 0], [...swarm, 0], fade(colors.s2, 0.7), 1.2, { dash: [3, 5], lift: 2 });
    if (step < 2) view.arrow([...now, 0], [tip[0] - now[0], tip[1] - now[1], 0], fade(colors.ink, 0.45), 2, 3);
    if (step >= 1) view.arrow([...now, 0], [...keep, 0], colors.s1, 4, 6);
    if (step >= 2) view.arrow([...first, 0], [...mine, 0], colors.s3, 4, 7);
    if (step >= 3) view.arrow([...second, 0], [...ours, 0], colors.s2, 4, 8);
    if (step >= 4) {
      view.arrow([...now, 0], [x - now[0], y - now[1], 0], colors.ink, 2.5, 9);
      if (on([x, y])) map.mark([x, y], "Next place", colors.ink, { lift: 12 });
    }
    map.mark(now, "Particle", colors.ink, { dx: -10, dy: 22 });
    if (step < 1) {
      view.dot([...tip, 0], 4, colors.muted, { lift: 9 });
      view.text([...tip, 0], "Last velocity", { dx: 8, dy: 16, color: colors.muted });
    }
    const short = view.width < 480;
    map.mark(own, "", colors.s3);
    view.text([...own, 0], short ? "Own best" : "Own best place", { dx: -11, align: "right", color: colors.s3 });
    star(view, swarm);
    view.text([...swarm, 0], short ? "Swarm" : "Best place of the swarm", { dx: 14, dy: -10, color: colors.s2 });
    view.flush();
  }

  draggable(map.view, () => Object.entries(places).filter(([name]) => name !== "tip" || steps.step < 1).map(([name, place]) => ({
    at: [...place, 0],
    move: (to) => {
      const next = map.relief.inside(to);
      // The velocity moves along with its particle.
      if (name === "now") places.tip = places.tip.map((v, i) => v + next[i] - place[i]);
      places[name] = next;
      change();
    },
  })));

  map.show("hills");
  change();
  steps.setMax(4);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
