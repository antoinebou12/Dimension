// One constraint and one push: the speed that a body wants, and what the push makes of it.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

/** Meters of arrow for a meter per second. */
const LENGTH = 0.28;
const SCENES = {
  wire: { name: "Bead on a wire", speed: [2.4, 2.6], friction: false },
  rod: { name: "Two balls and a rod", speed: [2.2, 2.4], friction: false },
  floor: { name: "Box on the floor", speed: [2, -3], friction: true },
};
const sign = (v) => digits(Math.abs(v) < 5e-4 ? 0 : v, 3).replace("-", "−");
const list = (values) => values.map(sign).join(", ");

export function mount(root, { ConstraintPush }) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([k, s]) => [k, s.name]), "wire", () => reset());
  const split = h("div", { class: "main-side" });
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  root.append(split);
  const canvas = stage(left, "A body with its speed as an arrow. A constraint takes away the part of the speed that is not allowed. Drag the tip of the arrow.", "tall");
  legend(left, [["s2", "Speed before, drag its tip"], ["s3", "Push"], ["s1", "Speed after"]]);
  const say = caption(left);

  const bar = controls(right);
  const change = () => (view.dirty = true);
  const range = { min: -5, max: 5, step: 0.1, format: (v) => `${sign(v)} m/s` };
  const sideways = bar.slider("Speed to the right", { ...range, value: 2.4 }, change);
  const upwards = bar.slider("Speed upwards", { ...range, value: 2.6 }, change);
  const mass = bar.slider("Mass", { min: 0.2, max: 5, step: 0.2, value: 1, format: (v) => `${digits(v)} kg` }, change);
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.4 }, change);
  const table = h("div", { class: "formulas" });
  right.append(table);
  const numbers = readouts(right, { rate: "Speed of C before", mass: "Effective mass", push: "Push λ", after: "Speed of C after" });
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [1.75, 1.35] });

  function reset() {
    const { speed, friction: rubs } = SCENES[scene.value];
    [sideways.value, upwards.value] = speed;
    mass.value = 1;
    friction.input.closest(".control").hidden = !rubs;
    view.dirty = true;
  }

  let last = null;

  draggable(view, () => {
    const [x, y] = last.places().slice(2, 4);
    return [{
      at: [x + LENGTH * sideways.value, y + LENGTH * upwards.value, 0],
      move: ([a, b]) => {
        sideways.value = (a - x) / LENGTH;
        upwards.value = (b - y) / LENGTH;
        view.dirty = true;
      },
    }];
  });

  function draw() {
    last?.free();
    last = new ConstraintPush(scene.value, mass.value, sideways.value, upwards.value, friction.value);
    const [places, corners, speeds, slopes, values] = [last.places(), last.corners(), last.speeds(), last.slopes(), last.numbers()];
    const [rate, effective, push, after] = values;
    const at = (i) => [places[2 * i], places[2 * i + 1], 0];
    const vector = (i, scale = LENGTH) => [scale * speeds[i], scale * speeds[i + 1], 0];
    view.clear();
    const quad = (i) => [0, 1, 2, 3].map((k) => [corners[8 * i + 2 * k], corners[8 * i + 2 * k + 1], 0]);
    const edge = mix(colors.shape, colors.ink, 0.35);
    const normal = [slopes[3], slopes[4]];
    if (scene.value === "wire") {
      const along = [normal[1], -normal[0]];
      view.line([-2.4 * along[0], -2.4 * along[1], 0], [2.4 * along[0], 2.4 * along[1], 0], colors.muted, 4);
      // The direction of J: only this part of the speed is wrong.
      view.line([-1.2 * normal[0], -1.2 * normal[1], 0], [1.2 * normal[0], 1.2 * normal[1], 0], colors.muted, 1.5, { dash: [5, 5] });
    } else if (scene.value === "rod") {
      view.line(at(0), at(1), colors.muted, 6);
      const [far, near] = [1.9, 0.9];
      view.line([-far * normal[0], -far * normal[1], 0], [-near * normal[0], -near * normal[1], 0], colors.muted, 1.5, { dash: [5, 5] });
      view.line([near * normal[0], near * normal[1], 0], [far * normal[0], far * normal[1], 0], colors.muted, 1.5, { dash: [5, 5] });
    } else {
      view.polygon(quad(0), { fill: mix(colors.shape, colors.stage, 0.4), stroke: edge, lift: -5 });
      view.polygon(quad(1), { fill: colors.shape, stroke: edge, width: 1.5, lift: -4 });
      const [x, y] = [places[4], places[5]];
      // The pushes that friction allows are between these two lines.
      for (const side of [-1, 1]) {
        const size = 0.95 / Math.hypot(1, friction.value);
        view.line([x, y, 0], [x + side * friction.value * size, y + size, 0], colors.muted, 1.5, { dash: [5, 5] });
      }
    }
    if (scene.value !== "floor") {
      for (const i of scene.value === "rod" ? [0, 1] : [1]) {
        const heavy = i ? mass.value : 1;
        view.ball(at(i), 0.12 * Math.cbrt(heavy) + 0.03, colors.shape);
      }
    }

    const start = at(1);
    view.arrow(start, vector(3), fade(colors.s2, 0.9), 3, 20);
    const tip = [start[0] + LENGTH * sideways.value, start[1] + LENGTH * upwards.value, 0];
    view.dot(tip, 7, colors.s2, { lift: 60 });
    // The push changes the speed by push / mass, and this is what the arrow shows.
    const [px, py] = [speeds[9] - speeds[3], speeds[10] - speeds[4]];
    if (scene.value === "floor") {
      view.arrow(at(2), [LENGTH * px, LENGTH * py, 0], colors.s3, 3, 30);
    } else {
      view.arrow(tip, [LENGTH * px, LENGTH * py, 0], colors.s3, 3, 30);
    }
    view.arrow(start, vector(9), colors.s1, 4, 40);
    if (scene.value === "rod") {
      view.arrow(at(0), [LENGTH * (speeds[6] - speeds[0]), LENGTH * (speeds[7] - speeds[1]), 0], colors.s1, 4, 40);
    }
    view.flush();

    const rows = [h("div", { class: "formula live" }, `J = (${list([...slopes.slice(0, 3)])} | ${list([...slopes.slice(3, 6)])})`)];
    rows.push(h("div", { class: "formula live" }, `v = (${list([...speeds.slice(0, 3)])} | ${list([...speeds.slice(3, 6)])})`));
    rows.push(h("div", { class: "formula live" }, `λ = −${digits(effective)} · ${rate < 0 ? `(${sign(rate)})` : sign(rate)} = ${sign(-effective * rate)}`));
    table.replaceChildren(...rows);
    numbers.set({
      rate: `${sign(rate)} m/s`,
      mass: `${digits(effective)} kg`,
      push: `${sign(push)} N s`,
      after: `${sign(after)} m/s`,
    });
    say(explain(push, values));
  }

  function explain(push, values) {
    if (scene.value === "wire") {
      return "The dashed line is the direction of J, across the wire. The push goes along it and takes away exactly this part of the speed. The part along the wire stays as it is. A bead with more mass needs a larger push for the same change.";
    }
    if (scene.value === "rod") {
      return "The rod only cares about the speed along it. The push acts on both balls, in opposite directions, so the left one starts to move too. The heavier the right ball is, the less it lets the rod turn it aside.";
    }
    if (push === 0) return "The corner moves away from the floor. A floor does not pull, so the push stays 0, although the formula asks for a negative one.";
    // J·v along the floor, after the push.
    const slides = Math.abs(values[7]) > 1e-3;
    return slides
      ? "The push of the floor and the push of friction are at the edge of the cone between the dashed lines. Friction cannot stop the corner, so it slides on. The box also starts to turn, because the push does not go through its middle."
      : "Both pushes together stay inside of the cone between the dashed lines. So the corner stops, and the box turns around it.";
  }

  reset();
  draw();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
