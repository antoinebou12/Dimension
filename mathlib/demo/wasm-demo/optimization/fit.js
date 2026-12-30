// Points with a curve, and the landscape of its errors over the two numbers of the curve.

import { View, colors, draggable, fade } from "../../demos/js/view.js";
import { Plot, label } from "../../demos/js/plot.js";
import { groups, strokePath } from "../../demos/js/fields.js";
import { Ground } from "../../demos/js/ground.js";
import { Relief } from "../../demos/js/relief.js";
import { h, stage } from "../../demos/js/ui.js";

/** The parts of a try from mathlib. */
export const readTries = (flat) =>
  groups(flat, 7).map(([a, b, sum, damping, da, db, next]) => ({ at: [a, b], sum, damping, step: [da, db], next, taken: next < sum }));

export const KINDS = {
  fading: {
    name: "Fading",
    formula: "y = a · e^(−b t)",
    names: ["a: height at the start", "b: how fast it fades"],
    points: [[0.06, 3.1], [0.23, 2.2], [0.4, 1.9], [0.6, 1.15], [0.83, 0.95], [1.07, 0.55], [1.33, 0.5], [1.65, 0.2]],
    x: [0, 1.8], y: [-0.3, 4.2], target: [2.75, 1.75, 0], fit: [2.55, 1.65], start: [0.9, 2.75],
  },
  filling: {
    name: "Filling up",
    formula: "y = a · t / (b + t)",
    names: ["a: height in the end", "b: time for the half"],
    points: [[0.3, 0.75], [0.8, 1.4], [1.4, 2.05], [2.1, 2.3], [3, 2.75], [3.9, 2.8], [5, 3.15]],
    x: [0, 5.4], y: [-0.3, 4.2], target: [3, 1.75, 0], fit: [2.75, 1.7], start: [1.2, 2.9],
  },
  wave: {
    name: "Wave",
    formula: "y = b · sin(a t)",
    names: ["a: rhythm", "b: height"],
    points: [[0.3, 0.9], [0.8, 1.75], [1.3, 1.5], [1.8, 0.4], [2.4, -1.1], [2.9, -1.7], [3.5, -1], [4.1, 0.55], [4.8, 1.8]],
    x: [0, 5.4], y: [-3, 3], target: [2.7, 1.2, 0], fit: [2.4, 1.55], start: [1.2, 0.5],
  },
};
export const kindOptions = Object.entries(KINDS).map(([name, { name: text }]) => [name, text]);

const COUNT = 140;

export class Fit {
  /** `onChange` is called after somebody moved a point or the start. */
  constructor(left, right, lib, onChange) {
    Object.assign(this, { lib, onChange, version: 0 });
    left.append(h("h3", {}, "The points and the curve"));
    this.canvas = stage(left, "Measured points with a curve that should go through them. The points can be moved.", "fit-stage");
    this.view = new View(this.canvas, { flat: true });
    right.append(h("h3", {}, "The sum of squares for every curve"));
    this.map = new Ground(right, "A landscape over the two numbers of the curve, with the sum of squares as its height", { className: "fit-stage" });
    this.relief = new Relief(this.map, (key, narrow, ...picture) => this.fit.picture(...picture));
    draggable(this.view, () => this.points.map((p, i) => this.plot().handle(p, (t, y) => {
      const { x: [x0, x1], y: [y0, y1] } = this.kind;
      const near = (v, low, high) => Math.max(low + 0.05, Math.min(high - 0.05, v));
      this.points[i] = [near(t, x0, x1), near(y, y0, y1)];
      this.rebuild();
      onChange();
    }, 30)));
    draggable(this.map, () => [{ at: [...this.start, 0], move: (to) => {
      this.start = this.relief.inside(to);
      onChange();
    } }]);
  }

  show(name) {
    this.name = name;
    this.kind = KINDS[name];
    this.points = this.kind.points.map((p) => [...p]);
    this.start = [...this.kind.start];
    this.rebuild();
    this.relief.show(this.key, 1, this.kind);
  }

  rebuild() {
    this.fit?.free();
    this.fit = new this.lib.WasmFit(this.name, Float64Array.from(this.points.flat()));
    this.key = `${this.name}${++this.version}`;
    this.relief.name = this.key;
    this.dirty = true;
  }

  get dirty() {
    return this.view.dirty || this.map.dirty;
  }

  set dirty(value) {
    this.view.dirty = this.map.dirty = value;
  }

  plot() {
    return new Plot(this.view, { x: this.kind.x, y: this.kind.y, box: [34, 14, -12, -36] });
  }

  /** The points, and the first curve with its distance to each of them. Curves are `[a, b, color, dash]`. */
  drawCurves(curves, text) {
    const { view, kind: { x: [x0, x1] }, points } = this;
    view.clear();
    const plot = this.plot();
    plot.axes({ x: "t", formatY: (v) => String(v).replace("-", "−") });
    const line = ([a, b]) => Array.from(this.fit.curve(a, b, x0, x1, COUNT)).map((v, i) => [x0 + ((x1 - x0) * i) / (COUNT - 1), v]);
    const [first] = curves;
    plot.clip(() => {
      for (const [t, y] of points) plot.line([[t, y], [t, this.fit.curve(first[0], first[1], t, t, 1)[0]]], colors.bad, 2);
      [...curves].reverse().forEach(([a, b, color, dash]) => plot.line(line([a, b]), color, 3, dash));
    });
    points.forEach((p) => plot.dot(p, 6, colors.ink));
    label(view.context, plot.right - 6, plot.top + 14, text, { align: "right" });
    view.flush();
  }

  /** The landscape, with the names of both numbers at its edges. */
  drawGround() {
    const { map, relief, kind } = this;
    map.clear();
    relief.draw();
    const [left, bottom, right, top] = map.solid ? map.land : relief.area;
    const [across, up] = kind.names;
    if (map.solid) {
      const [middle, side] = [map.project([(left + right) / 2, bottom, 0]), map.project([left, (bottom + top) / 2, 0])];
      const [down, out] = [[0, -1], [-1, 0]].map((v) => map.onCanvas(v)).map(([x, y]) => [x / Math.hypot(x, y), y / Math.hypot(x, y)]);
      map.push(30, (c) => {
        const cut = down[0] < 0 && middle[0] + 34 * down[0] < 6.5 * across.length + 8;
        label(c, cut ? 8 : middle[0] + 34 * down[0], cut ? map.height - 10 : Math.min(map.height - 8, middle[1] + 34 * down[1] + 34), across, { align: down[0] < 0 && !cut ? "right" : "left", light: true });
        const [x, y, leftwards] = [side[0] + 16 * out[0], Math.max(16, side[1] + 16 * out[1]), out[0] < 0];
        const narrow = leftwards && x < 6.5 * up.length + 8;
        label(c, narrow ? 8 : x, narrow ? 18 : y, up, { align: leftwards && !narrow ? "right" : "left", light: true });
      });
    } else {
      map.push(30, (c) => {
        label(c, map.width / 2, map.height - 9, `${across} →`, { align: "center", light: true });
        label(c, 10, 18, `↑ ${up}`, { light: true });
      });
    }
  }

  /** Where all steps from a place end, from the longest one to the shortest. */
  drawSteps([a, b], color) {
    const dampings = Float64Array.from({ length: 60 }, (_, i) => 10 ** (-4 + i / 6));
    const ends = groups(this.fit.stepsFor(a, b, dampings), 3).map(([da, db]) => [a + da, b + db]);
    strokePath(this.map, [...ends, [a, b]], color, 2.5, { lift: 3, dash: [2, 6], cut: true });
    return ends;
  }

  covers(place) {
    return !this.map.solid || this.map.shape?.covers(...place);
  }

  drawStep({ at, step, taken }) {
    const { map } = this;
    const color = taken ? colors.s3 : colors.bad;
    const goal = at.map((v, i) => v + step[i]);
    if (this.covers(goal)) map.arrow([...at, 0], [...step, 0], color, 3.5, 6);
    else strokePath(map, [at, goal], color, 3.5, { lift: 6, cut: true });
  }

  way(places, now) {
    strokePath(this.map, places.slice(0, now + 1), colors.ink, 2.5, { lift: 4 });
    strokePath(this.map, places.slice(now), fade(colors.ink, 0.25), 1.5, { lift: 2 });
    places.slice(0, now).forEach((p) => this.map.dot([...p, 0], 3.5, colors.ink, { lift: 5 }));
  }
}
