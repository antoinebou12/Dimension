// One line search: the ground, the cut through it along the arrow, and tries that get shorter.

import { View, colors, draggable, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { groups } from "../../demos/js/fields.js";
import { algorithm, caption, choice, controls, h, legend, player, stage } from "../../demos/js/ui.js";
import { Land, landOptions } from "./land.js";

const STARTS = {
  hills: { place: [-0.45, 1.0], way: [2.7, -0.2] },
  bowl: { place: [-1.7, 0.7], way: [2.9, -1.5] },
  banana: { place: [-1.1, 1.75], way: [1.5, -1.6] },
};
const BOWL = [5, 0.5, 0, 0];
/** The cut goes a bit further than the arrow. */
const FAR = 1.12;
const COUNT = 160;
const TRIES = 12;
const LINES = [
  [0, "promise = part · slope along the arrow", "Minus, because it goes down"],
  [0, "length = the whole arrow"],
  [0, "*while* height(length) > start + length · promise:", "Too high"],
  [1, "length = length · factor", "Try a shorter one"],
  [0, "go there", "Low enough"],
];

export function mount(root, lib) {
  const kind = choice(root, "Landscape", landOptions("hills", "bowl", "banana"), "hills", () => load());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const map = new Land(left, lib, "A landscape with an arrow, and the places on it that the line search tries");
  legend(left, [["s1", "Cut along the arrow"], ["bad", "Too high"], ["s3", "Low enough"]]);
  const say = caption(left);
  const steps = player(left, { label: "Try", interval: 1.2, onChange: () => explain() });

  side.append(h("h3", {}, "The height along the arrow"));
  const canvas = stage(side, "The height along the arrow as a curve, the line that a try has to stay below, and the tries", "cut-stage");
  const view = new View(canvas, { flat: true });
  legend(side, [["s2", "The try must not lie above this line"]]);
  const mark = algorithm(side, LINES);

  const row = controls(root);
  const promise = row.slider("Part of the promise", { min: 0.02, max: 0.95, step: 0.01, value: 0.6, format: (v) => `${Math.round(100 * v)}%` }, () => change());
  const shrink = row.slider("Each try is shorter by the factor", { min: 0.2, max: 0.9, step: 0.05, value: 0.9, format: (v) => v.toFixed(2) }, () => change());

  let place = [0, 0];
  let way = [1, 0];
  let tries = [];
  let cut = [];
  let start = 0;
  let slope = 0;

  function load() {
    map.show(kind.value, kind.value === "bowl" ? BOWL : undefined);
    ({ place, way } = STARTS[kind.value]);
    change();
  }

  function change() {
    const [height, sx, sy] = map.land.at(...place);
    [start, slope] = [height, sx * way[0] + sy * way[1]];
    cut = Array.from(map.land.cut(...place, FAR * way[0], FAR * way[1], COUNT)).map((v, i) => [(FAR * i) / (COUNT - 1), v]);
    tries = slope < 0 ? groups(map.land.lineSearch(...place, ...way, promise.value, shrink.value, 1, TRIES), 2) : [];
    steps.setMax(tries.length, tries.length);
    explain();
  }

  const limit = (length) => start + promise.value * slope * length;
  const good = ([length, height]) => height <= limit(length);

  function explain() {
    map.view.dirty = true;
    const now = Math.min(steps.step, tries.length);
    const last = tries[now - 1];
    mark(null);
    LINES.forEach((line, i) => (line[3] = [0, 1].includes(i) ? now === 0 : i === 4 ? last && good(last) : last && !good(last)));
    mark(true);
    if (!tries.length) return say("This arrow points uphill. A line search needs an arrow that starts downhill, so turn it around.");
    if (!now) return say("The arrow says where to go. But how far? The first try is its whole length.");
    const [length] = last;
    const size = length > 0.995 ? "The whole arrow" : `${Math.round(100 * length)}% of the arrow`;
    if (good(last)) return say(`${size} is low enough: the point lies below the line. Done after ${now === 1 ? "one try" : `${now} tries`}.`);
    if (now === tries.length) return say(`Still too high after ${now} tries. Here the search gives up.`);
    return say(last[1] > start ? `${size} ends higher than the start. Too far, so the next try is shorter.`
      : `${size} ends lower than the start, but not by as much as the line asks for. The next try is shorter.`);
  }

  const at = (length) => place.map((v, i) => v + length * way[i]);

  function drawMap() {
    const { view: ground } = map;
    map.ground();
    const now = Math.min(steps.step, tries.length);
    const line = [place, at(FAR)].map((p) => [...p, 0]);
    if (ground.solid) {
      ground.fence(line, colors.s1, { alpha: 0.15, lift: 1 });
      ground.trail(line, colors.s1, 2.5, { lift: 2, cut: true });
    }
    ground.arrow([...place, 0], [...way, 0], ground.solid ? colors.ink : colors.s1, 3, 3);
    tries.slice(0, now).forEach((one, i) => map.mark(at(one[0]), String(i + 1), good(one) ? colors.s3 : colors.bad, { radius: i === now - 1 ? 7 : 5, lift: 6 + 0.1 * i }));
    map.mark(place, "Start", colors.ink);
    ground.flush();
  }

  function drawCut() {
    view.clear();
    const now = Math.min(steps.step, tries.length);
    const heights = [...cut.map(([, v]) => v), limit(FAR)];
    const [low, high] = [Math.min(...heights), Math.max(...heights)];
    const plot = new Plot(view, { x: [0, FAR], y: [low - 0.1 * (high - low), high + 0.08 * (high - low)], box: [16, 16, -12, -36] });
    const { c, bottom, top } = plot;
    // Lengths that would be fine, as a stripe on the axis.
    if (slope < 0) {
      for (let i = 1; i < COUNT; i++) if (good(cut[i])) plot.bar(cut[i - 1][0], cut[i][0], plot.y[0], plot.y[1], fade(colors.s3, 0.13));
    }
    plot.axes({ x: "Part of the arrow", xs: [0, 0.25, 0.5, 0.75, 1], ys: [], formatX: (v) => `${100 * v}%` });
    plot.line([[0, start], [FAR, start]], colors.muted, 1, [3, 5]);
    if (slope < 0) {
      plot.clip(() => plot.line([[0, start], [FAR, start + slope * FAR]], colors.muted, 1.5, [2, 5]));
      plot.line([[0, start], [FAR, limit(FAR)]], colors.s2, 2.5);
    }
    plot.line(cut, colors.s1, 3);
    tries.slice(0, now).forEach((one, i) => {
      const color = good(one) ? colors.s3 : colors.bad;
      if (i === now - 1) plot.line([one, [one[0], limit(one[0])]], color, 2, [2, 4]);
      plot.dot(one, i === now - 1 ? 7 : 5, color);
      const above = plot.py(one[1]) - top > 30;
      plot.label(plot.px(one[0]), plot.py(one[1]) + (above ? -12 : 22), String(i + 1), { align: "center", color });
    });
    plot.dot([0, start], 6, colors.ink);
    c.textAlign = "left";
    if (slope < 0) plot.label(plot.left + 8, bottom - 8, "Green: low enough", { color: colors.muted, light: true });
    view.flush();
  }

  function draw() {
    drawMap();
    drawCut();
  }

  draggable(map.view, () => [
    { at: [...at(1), 0], move: (to) => aim(map.relief.inside(to)) },
    { at: [...place, 0], move: (to) => {
      place = map.relief.inside(to);
      change();
    } },
  ]);

  function aim(to) {
    const next = to.map((v, i) => v - place[i]);
    if (Math.hypot(...next) < 0.08 * map.view.fit[1]) return;
    way = next;
    change();
  }

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (map.view.dirty || view.dirty) draw();
      map.view.dirty = view.dirty = false;
    },
  };
}
