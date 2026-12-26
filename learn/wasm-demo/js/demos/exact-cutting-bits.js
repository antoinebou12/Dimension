// How long the numbers of the exact kernel get, from a coordinate to the answer.

import { barChart } from "../chart.js";
import { caption, controls } from "../ui.js";

const NAMES = [
  "Coordinate of a corner", "Plane: its direction", "Plane: its offset", "Two directions multiplied",
  "Point: w", "Point: x, y and z", "Side of a plane",
];
/** Integers with a sign, and the bits that are left for the number. */
const INTEGERS = [["i32", 31], ["i64", 63], ["i128", 127], ["Int256", 255]];

export function mount(root, { exactBits }) {
  const chart = barChart(root, { title: "Bits of the largest number", format: String });
  const say = caption(root);
  const bar = controls(root);
  const grid = bar.slider("Bits of the grid", { min: 8, max: 32, value: 26, format: (b) => `${b} and a sign` }, () => draw());

  function draw() {
    const bits = exactBits(grid.value);
    const smallest = (n) => INTEGERS.find(([, room]) => n <= room)?.[0];
    chart.update([...bits].map((value, i) => ({
      name: `${NAMES[i]} (${smallest(value) ?? "too long"})`,
      value,
      color: smallest(value) ? (value > 127 ? "s2" : "s1") : "bad",
    })));
    const last = bits[6];
    say(last > 255
      ? `The last sum can need ${last} bits, and an integer with 256 bits has room for 255 and the sign. An overflow would give a wrong side, just like rounding does.`
      : last <= 127
        ? `With so few bits, the integers that Rust has are enough. But the grid is coarse: on a block of one meter, one step is ${step()} long.`
        : `Everything fits into 256 bits. On a block of one meter, one step of this grid is ${step()} long.${grid.value === 26 ? " One more bit would be too much." : ""}`);
  }

  /** Length of a step if the grid goes from one side of a meter to the other, with zero in the middle. */
  function step() {
    const meters = 2 ** -(grid.value + 1);
    const [size, unit] = meters >= 1e-4 ? [1e3, "mm"] : meters >= 1e-7 ? [1e6, "µm"] : [1e9, "nm"];
    return `${Number((meters * size).toPrecision(2))} ${unit}`;
  }

  draw();
  return { redraw: draw };
}
