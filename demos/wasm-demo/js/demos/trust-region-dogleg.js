// One bowl and one circle: the way straight downhill, the path with one bend, and the best step.

import { View, colors, draggable, fade } from "../view.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { Plot } from "../plot.js";
import { note } from "../bowl.js";
import { Ground, blockShape, bowlShape } from "../ground.js";
import { landHeights } from "../relief.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

const FIT = [4, 2.9];
const MOST = 4.5;
const TURN = 0.45;
const SAMPLES = 90;

export function mount(root, { TrustCircle }) {
  const kind = choice(root, "Shape of the ground", [["bowl", "A bowl"], ["pass", "A pass"]], "bowl", () => change());
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Ground(left, "A bowl, a circle around the place where you stand, and three steps inside of it", { className: "tall", fit: FIT, yaw: 0.35, pitch: 1.15, tall: 0.6 });
  legend(left, [["s2", "Straight downhill"], ["s3", "Path with one bend"], ["s1", "Best step for each size of the circle"]]);
  const say = caption(left);
  const chart = new View(stage(side, "How far down each of the three steps goes, for all sizes of the circle"), { flat: true });
  const out = readouts(side, { down: "Straight downhill gets", path: "The path gets", best: "Best possible gain" });
  const row = controls(root);
  const radius = row.slider("Radius of the circle", { min: 0.1, max: MOST, step: 0.05, value: 1.7, format: (v) => v.toFixed(2) }, () => change());
  const narrow = row.slider("How narrow the bowl is", { min: 1, max: 20, step: 1, value: 8 }, () => change());

  let place = [-2.6, -0.6];
  let ground = null;
  let steps = null;
  let curve = [];
  let gains = [];

  function change() {
    ground?.free();
    const pass = kind.value === "pass";
    ground = new TrustCircle(pass ? -0.5 : 1, narrow.value, TURN, ...place, radius.value);
    const [cx, cy, down, px, py, path, bx, by, best, kx, ky, jx, jy] = ground.steps();
    steps = { cauchy: [cx, cy], path: [px, py], best: [bx, by], corner: [kx, ky], jump: [jx, jy], gains: { down, path, best } };
    curve = groups(ground.curve(MOST, SAMPLES), 2);
    gains = groups(ground.gains(MOST, SAMPLES), 4);
    const part = (gain) => (Number.isNaN(gain) ? "no path" : best > 0 ? `${Math.min(100, (100 * gain) / best).toFixed(gain / best > 0.999 ? 0 : 1)}% of the best` : "–");
    out.set({ down: part(down), path: part(path), best: digits(best) });
    explain();
    view.dirty = true;
  }

  function explain() {
    const size = Math.hypot(...steps.jump);
    const bend = Math.hypot(...steps.corner);
    if (kind.value === "pass") say("The ground bends up in one direction and down in the other. Newton's jump would lead to the cross, where the ground is flat but not lowest. There is no path with a bend here. The method takes the best step, which always leads down.");
    else if (Math.hypot(...place) < 0.05) say("You stand on the lowest place already.");
    else if (radius.value >= size) say("The circle holds the lowest place of the bowl, so the step is the whole jump of Newton's method.");
    else if (radius.value <= bend) say("A small circle: the path leaves it on the first piece. In a tiny circle, straight downhill is the best that you can do.");
    else say("The path goes straight downhill until the ground would go up again. There it bends towards the lowest place of the bowl. The step ends where the path leaves the circle.");
  }

  const from = (step) => [place[0] + step[0], place[1] + step[1]];

  /** The ground in 3D: a bowl that ends a bit above your place, or a pass. */
  function drawGround() {
    const { area } = view;
    const [long, short] = [kind.value === "pass" ? -0.5 : 1, narrow.value];
    const [c, s] = [Math.cos(TURN), Math.sin(TURN)];
    const height = (x, y) => 0.5 * (long * (c * x + s * y) ** 2 + short * (c * y - s * x) ** 2);
    if (kind.value === "bowl") {
      const rim = Math.max(3, 1.5 * height(...place));
      view.setShape(["bowl", rim, short, ...area].join(), () => bowlShape(area, [0, 0], (x, y) => height(x, y) / rim));
    } else {
      view.setShape(["pass", short, ...area].join(), () => {
        const [columns, rows] = [100, 72];
        const all = Float64Array.from({ length: columns * rows }, (_, i) => {
          const [u, v] = [(i % columns) / (columns - 1), Math.floor(i / columns) / (rows - 1)];
          // The steep sides would make the pass look flat.
          return Math.cbrt(height(area[0] + u * (area[2] - area[0]), area[3] - v * (area[3] - area[1])));
        });
        const [low, high] = [Math.min(...all), Math.max(...all)];
        return blockShape(area, columns, rows, all.map((v) => (v - low) / (high - low)));
      });
    }
    view.drawShape(landHeights());
  }

  function draw() {
    view.clear();
    if (view.solid) drawGround();
    strokePieces(view, groups(ground.bowlLines(Math.max(...FIT) * 1.6, 22), 4), fade(colors.ink, 0.2), 1.2, { lift: -10 });
    view.circle(place, radius.value, { fill: fade(colors.muted, 0.12), stroke: colors.ink, width: 1.8, lift: -5 });
    const has = kind.value === "bowl";
    strokePath(view, [place, ...curve.map(from)], colors.s1, 2, { lift: 1, dash: [6, 5] });
    if (has) {
      const [corner, jump] = [from(steps.corner), from(steps.jump)];
      strokePath(view, [place, corner, jump], fade(colors.s3, 0.35), 3, { lift: 0 });
      const bent = Math.hypot(...steps.corner) < radius.value;
      strokePath(view, bent ? [place, corner, from(steps.path)] : [place, from(steps.path)], colors.s3, 4, { lift: 3 });
      view.dot([...corner, 0], 4, bent ? colors.s3 : fade(colors.s3, 0.6), { lift: 4 });
      if (Math.hypot(steps.corner[0], steps.corner[1]) > 0.35) note(view, [...corner, 0], "Bend", { dx: -10, dy: -10, color: colors.s3, lift: 20 });
    } else {
      view.arrow([...place, 0], [...steps.cauchy, 0], colors.s2, 2.5, 2);
      view.arrow([...place, 0], [...steps.best, 0], colors.s1, 3.5, 3);
    }
    view.dot([...from(steps.cauchy), 0], 6, colors.s2, { lift: 6 });
    view.dot([...from(steps.best), 0], 6, colors.s1, { lift: 7 });
    if (has) view.dot([...from(steps.path), 0], 7, colors.s3, { lift: 8 });
    view.dot([0, 0, 0], 4, colors.ink, { lift: 9 });
    note(view, [0, 0, 0], has ? "Newton's jump ends here" : "Flat ground", { dx: 10, dy: 18, lift: 20 });
    view.dot([...place, 0], 7, colors.ink, { lift: 10 });
    note(view, [...place, 0], "You", { dx: -10, dy: -12, lift: 20 });
    // The handle for the size of the circle.
    view.dot([...edge(), 0], 6, colors.ink, { lift: 10 });
    view.flush();
    drawChart(has);
  }

  /** Where the handle of the circle is: beside the way to the middle, where there is room and ground. */
  function edge() {
    const ahead = Math.hypot(...place) > 0.05 ? Math.atan2(-place[1], -place[0]) : 0;
    const side = Math.cos(ahead) * place[1] > 0 ? -1 : 1;
    const spots = [90, 60, 35].flatMap((turn) => [side, -side].map((s) => {
      const angle = ahead + (s * turn * Math.PI) / 180;
      return [place[0] + radius.value * Math.cos(angle), place[1] + radius.value * Math.sin(angle)];
    }));
    return (view.solid && spots.find(([x, y]) => view.shape?.covers(x, y))) || spots[0];
  }

  function drawChart(has) {
    chart.clear();
    const top = 1.12 * Math.max(1e-6, gains.at(-1)[3]);
    const plot = new Plot(chart, { x: [0, MOST], y: [0, top], box: [46, 26, -12, -40] });
    plot.axes({ x: "Radius of the circle", y: "Gain" });
    plot.stroke([[plot.px(radius.value), plot.top], [plot.px(radius.value), plot.bottom]], colors.muted, 1.5, [6, 4]);
    plot.line(gains.map(([r, , , best]) => [r, best]), colors.s1, 2.5, [6, 5]);
    if (has) plot.line(gains.map(([r, , path]) => [r, path]), colors.s3, 2.5);
    plot.line(gains.map(([r, down]) => [r, down]), colors.s2, 2.5);
    const { down, path, best } = steps.gains;
    plot.dot([radius.value, best], 5, colors.s1);
    plot.dot([radius.value, down], 5, colors.s2);
    if (has) plot.dot([radius.value, path], 5, colors.s3);
  }

  const clamp = (v, most) => Math.max(-most, Math.min(most, v));
  draggable(view, () => [
    { at: [...edge(), 0], reach: 22, move: ([x, y]) => ((radius.value = Math.hypot(x - place[0], y - place[1])), change()) },
    { at: [...place, 0], move: ([x, y]) => ((place = [clamp(x, FIT[0] - 0.3), clamp(y, FIT[1] - 0.3)]), change()) },
  ]);
  change();
  return {
    redraw: draw,
    frame() {
      if (view.dirty || chart.dirty) draw();
      view.dirty = chart.dirty = false;
    },
  };
}
