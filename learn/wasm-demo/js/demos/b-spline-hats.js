// A curve that ten points pull on, and below it how strong each of them pulls.

import { View, colors, draggable, fade, mix } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { sheet, letters, stroke } from "../flat.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { percent } from "../mesh.js";

const POINTS = [-4.6, -1.3, -4.1, 1.1, -2.7, 1.8, -1.7, 0.1, -1.1, -1.7, 0.3, -1.6, 1.2, 0.7, 2.2, 1.8, 3.6, 1.2, 4.5, -1.3];
const KNOTS = [["ends", "Through both ends"], ["even", "Even everywhere"], ["corner", "A corner in the middle"]];
const PIECE = 40;
/** Seconds from one end to the other, until the reader moves the slider. */
const TRIP = 9;

export function mount(root, { SplineLine }) {
  const view = new View(stage(root, "A smooth curve that is pulled by ten points, and the place that is chosen on it"), { flat: true, fit: [5, 2.35] });
  const hats = sheet(root, "The hat function of each point along the curve", "small");
  hats.canvas.style.marginTop = "0.6rem";
  const say = caption(root);
  const row = controls(root);
  const place = row.slider("Place on the curve", { min: 0, max: 100, step: 0.5, value: 30, format: (v) => `${v} %` }, () => {
    moving = false;
    dirty = true;
  });
  const degree = row.slider("Degree", { min: 1, max: 3, value: 3 }, () => load());
  const knots = row.select("Knots", KNOTS, "ends", () => load());
  row.button("Add a knot here", () => add());
  row.button("Start again", () => load(POINTS));
  const out = readouts(root, { pull: "Points that pull here", sum: "All pulls together", share: "The orange point moves", count: "Control points" });

  let moving = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let time = 0.3 * TRIP;
  let dirty = true;
  let chosen = 4;
  let line = null;
  let points = POINTS;
  let added = "";

  function load(from = points.length === POINTS.length ? points : POINTS) {
    line?.free();
    line = new SplineLine(knots.value, degree.value, new Float64Array(from));
    points = Array.from(line.points());
    chosen = Math.min(chosen, points.length / 2 - 1);
    added = "";
    dirty = true;
  }

  /** The chosen place as a number between the first and the last knot. */
  function where() {
    const [start, end] = line.domain();
    return start + ((end - start) * place.value) / 100;
  }

  function add() {
    moving = false;
    try {
      line.insert(where());
      points = Array.from(line.points());
      added = "The curve is the same as before, but it has one point more, and the points are closer to it.";
    } catch {
      added = "No more knots fit at this place.";
    }
    dirty = true;
  }

  const at = (i) => [points[2 * i], points[2 * i + 1], 0];

  function drawCurve(pulls, t) {
    view.clear();
    const all = pulls.map((_, i) => at(i));
    strokePath(view, all, colors.muted, 1.2, { dash: [4, 5] });
    const [start, end] = line.domain();
    strokePath(view, groups(line.line(start, end, 8 * PIECE), 2).map(([x, y]) => [x, y, 0]), colors.ink, 3, { lift: 1 });
    const [from, to] = line.reach(chosen);
    if (to > from) strokePath(view, groups(line.line(from, to, 6 * PIECE), 2).map(([x, y]) => [x, y, 0]), colors.s2, 4.5, { lift: 2 });
    const here = [...line.at(t), 0];
    pulls.forEach((pull, i) => {
      const color = i === chosen ? colors.s2 : colors.s1;
      if (pull > 1e-9) {
        view.line(here, all[i], fade(color, 0.75), 1 + 7 * pull, { lift: 3 });
        const under = all[i][1] < here[1];
        view.text(all[i], percent(pull), { dx: 0, dy: under ? 24 : -14, align: "center" });
      }
      view.dot(all[i], 5 + 5 * pull, pull > 1e-9 ? color : mix(color, colors.stage, 0.5), { lift: 4 });
    });
    view.dot(here, 6, colors.ink, { lift: 5 });
    view.flush();
  }

  function drawHats(pulls, t) {
    const { context: c, width, height } = hats;
    hats.clear();
    const [start, end] = line.domain();
    const [left, right, top, bottom] = [14, width - 14, 26, height - 26];
    const x = (v) => left + ((v - start) / (end - start)) * (right - left);
    const y = (v) => bottom - v * (bottom - top);
    letters(c, "How strong each point pulls", left, 12, { align: "left", color: colors["ink-2"] });
    const steps = 6 * PIECE;
    const rows = Array.from({ length: steps + 1 }, (_, i) => line.pulls(start + ((end - start) * i) / steps));
    const curve = (k) => rows.map((values, i) => [left + ((right - left) * i) / steps, y(values[k])]);
    const known = new Set();
    for (const knot of line.knots()) {
      if (knot < start || knot > end || known.has(knot)) continue;
      known.add(knot);
      stroke(c, [[x(knot), top], [x(knot), bottom + 6]], colors.line, 1);
    }
    stroke(c, [[left, bottom], [right, bottom]], colors.muted, 1);
    letters(c, "Lines: knots", right, height - 9, { align: "right", size: 12, weight: 400, color: colors["ink-2"] });
    pulls.forEach((_, k) => k !== chosen && stroke(c, curve(k), colors.s1, 1.8));
    const own = curve(chosen);
    c.beginPath();
    c.moveTo(left, bottom);
    own.forEach(([a, b]) => c.lineTo(a, b));
    c.lineTo(right, bottom);
    c.fillStyle = fade(colors.s2, 0.18);
    c.fill();
    stroke(c, own, colors.s2, 3);
    stroke(c, [[x(t), top - 4], [x(t), bottom]], colors.ink, 1.5);
    pulls.forEach((pull, k) => {
      if (pull < 1e-9) return;
      c.beginPath();
      c.arc(x(t), y(pull), 4, 0, 7);
      c.fillStyle = k === chosen ? colors.s2 : colors.s1;
      c.fill();
    });
  }

  function draw() {
    const t = where();
    const pulls = Array.from(line.pulls(t));
    drawCurve(pulls, t);
    drawHats(pulls, t);
    const active = pulls.filter((pull) => pull > 1e-9).length;
    const [start, end] = line.domain();
    const [from, to] = line.reach(chosen);
    out.set({
      pull: active,
      sum: percent(pulls.reduce((a, b) => a + b, 0)),
      share: `${percent((to - from) / (end - start))} of the curve`,
      count: pulls.length,
    });
    say(added || (active === 1
      ? "Only one point pulls here, so the curve goes right through it."
      : `The moving dot is the mean of ${active} points. Each counts as much as its hat is high here.`));
  }

  draggable(view, () => Array.from({ length: points.length / 2 }, (_, i) => ({
    at: at(i),
    move([x, y]) {
      chosen = i;
      const inside = (v, most) => Math.max(-most, Math.min(most, v));
      [points[2 * i], points[2 * i + 1]] = [inside(x, 4.8), inside(y, 2.1)];
      line.movePoint(i, points[2 * i], points[2 * i + 1]);
      added = "";
    },
  })));
  load();
  return {
    redraw: draw,
    frame(dt) {
      if (moving) {
        time += dt;
        const part = (time / TRIP) % 2;
        place.value = 100 * (part < 1 ? part : 2 - part);
        dirty = true;
      }
      if (dirty || view.dirty || hats.dirty) draw();
      dirty = view.dirty = hats.dirty = false;
    },
  };
}
