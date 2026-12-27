// The four ways to deform a rod, on a stack of thin slices, and what each one costs.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { circle, diskShape } from "../shapes.js";
import { add, axisAngle, multiply, rotate, scale } from "../math.js";
import { RUBBER } from "../rod-scene.js";

const SLICES = 13;
/** The picture shows a piece of a rod with 1 cm of radius. Everything is in meters. */
const [RADIUS, LONG] = [0.01, 0.06];
const GAP = LONG / (SLICES - 1);

const [YOUNG, POISSON] = RUBBER;
const SHEAR = YOUNG / (2 * (1 + POISSON));
const AREA = Math.PI * RADIUS ** 2;
const ROUND = (Math.PI * RADIUS ** 4) / 4;

const WAYS = {
  stretch: {
    name: "Stretch",
    most: 0.3,
    show: (v) => `${(100 * v).toFixed(0)} %`,
    formula: "E · A",
    stiffness: YOUNG * AREA,
    text: "The slices move apart. Each point knows its neighbors, so a chain of points is enough for this one.",
  },
  shear: {
    name: "Shear",
    most: 0.3,
    show: (v) => `${(100 * v).toFixed(0)} %`,
    formula: "0.9 · G · A",
    stiffness: 0.9 * SHEAR * AREA,
    text: "The slices slide over each other. They still look along the old line, but the rod goes somewhere else. In a thin rod this is almost nothing, but it is what keeps the arrows and the line together.",
  },
  bend: {
    name: "Bend",
    most: 25,
    show: (v) => `radius ${v ? digits(100 / Math.abs(v), 3) : "∞"} cm`,
    formula: "E · π r⁴ / 4",
    stiffness: YOUNG * ROUND,
    text: "Each slice is turned a little against the one before. The outside gets longer and the inside shorter.",
  },
  twist: {
    name: "Twist",
    most: 50,
    show: (v) => `${digits((v * LONG * 180) / Math.PI, 3)}° in 6 cm`,
    formula: "G · π r⁴ / 2",
    stiffness: 2 * SHEAR * ROUND,
    text: "Each slice is turned around the rod. The middle line does not move at all, so no chain of points can see this. Only the arrows know it.",
  },
};

export function mount(root) {
  const pick = choice(root, "What to do with the rod", Object.entries(WAYS).map(([id, { name }]) => [id, name]), "twist", () => restart());
  const canvas = stage(root, "A piece of a rod as a stack of slices, each with an arrow painted on it", "low");
  const view = new View(canvas, { fit: [0.048, 0.022], yaw: 0.55, pitch: 0.3 });
  const solids = new Solids(view);
  const bar = controls(root);
  const amount = bar.slider("How much", { min: -100, max: 100, step: 5, value: 70, format: (v) => WAYS[pick.value].show((v / 100) * WAYS[pick.value].most) }, () => (view.dirty = true));
  const numbers = readouts(root, { formula: "Stiffness", stiffness: "For this rubber", twice: "If it is twice as thick" });
  const say = caption(root);
  const disk = diskShape(circle(RADIUS, 40), 0.3 * GAP);
  // The disk looks along the z axis, and the rod along the x axis.
  const upright = axisAngle([0, 1, 0], Math.PI / 2);

  function restart() {
    amount.value = 70;
    const { formula, stiffness, text } = WAYS[pick.value];
    const thin = pick.value === "bend" || pick.value === "twist";
    numbers.set({ formula, stiffness: thin ? `${digits(1e6 * stiffness, 3)} N·mm²` : `${digits(stiffness, 3)} N`, twice: thin ? "16 times stiffer" : "4 times stiffer" });
    say(text);
    view.dirty = true;
  }

  /** Where each slice is, and how it is turned. */
  function slices() {
    const v = (amount.value / 100) * WAYS[pick.value].most;
    let [place, turn] = [[0, 0, 0], [1, 0, 0, 0]];
    const all = [{ place, turn }];
    const axis = { bend: [0, 0, 1], twist: [1, 0, 0] }[pick.value];
    for (let i = 1; i < SLICES; i++) {
      const step = { stretch: [GAP * (1 + v), 0, 0], shear: [GAP, GAP * v, 0] }[pick.value] ?? [GAP, 0, 0];
      const half = axis ? axisAngle(axis, (v * GAP) / 2) : [1, 0, 0, 0];
      turn = multiply(half, turn);
      place = add(place, rotate(turn, step));
      turn = multiply(half, turn);
      all.push({ place, turn });
    }
    const middle = scale(add(all[0].place, all.at(-1).place), -0.5);
    return all.map((slice) => ({ ...slice, place: add(slice.place, middle) }));
  }

  function draw() {
    view.clear();
    const all = slices();
    solids.draw(all.map(({ place, turn }) => ({ mesh: disk, place, turn: multiply(turn, upright), color: colors.shape })));
    view.path(all.map(({ place }) => place), colors.s1, 2.5, { lift: 1 });
    for (const { place, turn } of all) view.arrow(place, rotate(turn, [0, 1.35 * RADIUS, 0]), colors.s2, 2, 1);
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
