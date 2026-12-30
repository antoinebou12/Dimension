// Gradient descent twice: with a line search in each step, and always with the same factor.

import { colors, fade } from "../../demos/js/view.js";
import { groups, strokePath } from "../../demos/js/fields.js";
import { lineChart } from "../../demos/js/chart.js";
import { caption, choice, controls, h, legend, player } from "../../demos/js/ui.js";
import { Land, landOptions } from "./land.js";

const STEPS = 40;
const STARTS = { bowl: [-2.1, 1.1], banana: [-1.2, 1.7], hills: [-0.2, 0.6] };
const BOWL = [6.5, 0.5, 0.6, -0.4];

export function mount(root, lib) {
  const kind = choice(root, "Landscape", landOptions("bowl", "banana", "hills"), "bowl", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new Land(left, lib, "A landscape with two walks downhill, one with a line search and one with a fixed factor");
  legend(left, [["s3", "With a line search"], ["s2", "Always the same factor"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.35, onChange: () => explain() });
  const chart = lineChart(side, { title: "Height after each step", x: "Steps", y: "Height", height: 300 });

  const row = controls(root);
  const factor = row.slider("Factor", { min: -2.5, max: 0, step: 0.01, value: -0.51, format: (v) => (10 ** v).toFixed(3) }, () => change());

  let start = [0, 0];
  let searched = [];
  let fixed = [];
  let lost = false;

  function load() {
    map.show(kind.value, kind.value === "bowl" ? BOWL : undefined);
    start = STARTS[kind.value];
    change();
  }

  function change() {
    const length = 10 ** factor.value;
    searched = groups(map.land.descend(...start, 0.1, 0.5, 1, 40, STEPS), 3);
    fixed = groups(map.land.descend(...start, 0.1, 0.5, length, 1, STEPS), 3);
    // Far outside of the picture, the walk is over.
    const out = fixed.findIndex(([x, y]) => !(Math.hypot(x - map.view.target[0], y - map.view.target[1]) < 4 * map.view.fit[0]));
    lost = out >= 0;
    if (lost) fixed.length = Math.max(1, out);
    steps.setMax(Math.max(searched.length, fixed.length) - 1, steps.step);
    explain();
  }

  function explain() {
    map.view.dirty = true;
    if (!searched.length) return;
    const now = steps.step;
    const top = Math.max(searched[0][2], fixed[0][2]) * 1.6;
    const shown = (walk) => walk.map(([, , height], i) => [i, height]).filter(([, height]) => height <= top);
    chart.update({ marker: now, series: [{ name: "Line search", color: "s3", points: shown(searched) }, { name: "Same factor", color: "s2", points: shown(fixed) }] });
    const [a, b] = [searched.at(-1)[2], fixed.at(-1)[2]];
    if (now === 0) say("Both walks start at the same place and always go straight downhill. The slope gives the direction, and the length is slope · factor.");
    else if (now < Math.max(searched.length, fixed.length) - 1) say("The line search looks for a new factor in each step. The other walk trusts one factor everywhere.");
    else if (lost || b > fixed[0][2]) say(`The fixed factor is too large here. The steps land higher and higher on the other side${lost ? ", until the walk leaves the picture" : ""}. The line search never goes up.`);
    else if (b > a + 0.02 * (searched[0][2] - a)) say("The fixed factor is safe here, but small, so this walk is still on its way. The line search takes longer steps where it can.");
    else say("This factor happens to fit, so both arrive. On another ground, the same number can be far too large.");
  }

  function draw() {
    const { view } = map;
    map.ground();
    const now = steps.step;
    for (const [walk, color, lift] of [[fixed, colors.s2, 4], [searched, colors.s3, 6]]) {
      const places = walk.map(([x, y]) => [x, y]);
      const at = Math.min(now, places.length - 1);
      strokePath(view, places.slice(0, at + 1), color, 2.5, { lift, cut: true });
      const inside = (p) => !view.solid || view.shape?.covers(...p);
      places.slice(1, at).filter(inside).forEach((p) => view.dot([...p, 0], 3.5, fade(color, 0.9), { lift: lift + 0.5 }));
      if (inside(places[at])) view.dot([...places[at], 0], 7, color, { lift: lift + 1 });
    }
    map.mark(start, "Start", colors.ink, { radius: 5, lift: 9 });
    view.flush();
  }

  map.drag(() => [start], (to) => {
    start = to;
    change();
  });
  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty) draw();
      map.view.dirty = false;
    },
  };
}
