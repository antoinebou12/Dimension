// Points next to a line, colored by the side that rounded and exact numbers put them on.

import { View, colors, rgb } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { count, percent } from "../mesh.js";
import { Pixels } from "../pixels.js";

const POINTS = 64;

export function mount(root, { exactSigns }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [rounded, exact] = [["With f32", "f32"], ["With whole numbers", "whole numbers"]].map(([title, name]) => {
    const box = h("div", {}, h("h3", {}, title));
    pair.append(box);
    const canvas = stage(box, `A square of points next to a line, colored by the side that ${name} put them on`, "square");
    return { view: new View(canvas, { flat: true }), pixels: new Pixels(POINTS, POINTS), signs: null };
  });
  legend(root, [["s1", "Left of the line"], ["s2", "Right of the line"], ["ink", "On the line"]]);
  const say = caption(root);
  const bar = controls(root);
  const zoom = bar.slider("Distance of the points", { min: 0, max: 8, value: 0, format: (z) => (2 ** (z - 24)).toExponential(1) }, () => ask());
  const numbers = readouts(root, { wrong: "Wrong answers of f32", on: "“On the line” from f32", really: "Really on the line" });

  function ask() {
    const all = exactSigns(POINTS, 2 ** zoom.value);
    [rounded.signs, exact.signs] = [all.subarray(0, POINTS ** 2), all.subarray(POINTS ** 2)];
    const wrong = rounded.signs.reduce((sum, sign, i) => sum + (sign !== exact.signs[i]), 0);
    const zeros = ({ signs }) => count(signs.reduce((sum, sign) => sum + (sign === 0), 0));
    numbers.set({ wrong: `${count(wrong)} of ${count(POINTS ** 2)} (${percent(wrong / POINTS ** 2)})`, on: zeros(rounded), really: zeros(exact) });
    say(zoom.value === 0
      ? "These points are about as close together as f32 allows. The real line runs from corner to corner, but the rounded answers make blocks out of it."
      : wrong
        ? "From farther away, only the points next to the line get a wrong side. The blocks are still there, but they are smaller now."
        : "At this distance and farther away, all answers are right.");
    paint();
  }

  function paint() {
    const palette = { 1: rgb(colors.s1), [-1]: rgb(colors.s2), 0: rgb(colors.ink) };
    for (const { view, pixels, signs } of [rounded, exact]) {
      // The first row of points is the lowest one.
      pixels.paint((i) => palette[signs[(POINTS - 1 - Math.floor(i / POINTS)) * POINTS + (i % POINTS)]]);
      view.clear();
      const { x, y, scale } = pixels.fit(view);
      // The real line, through the middle of the points in the diagonal.
      const { context } = view;
      const size = POINTS * scale;
      context.beginPath();
      context.moveTo(x, y + size);
      context.lineTo(x + size, y);
      context.strokeStyle = colors.stage;
      context.lineWidth = 1.5;
      context.stroke();
      view.dirty = false;
    }
  }

  ask();
  return {
    redraw: paint,
    frame() {
      if (rounded.view.dirty || exact.view.dirty) paint();
    },
  };
}
