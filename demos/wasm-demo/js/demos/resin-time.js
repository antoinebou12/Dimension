// Why ten parts take as long as one with resin, and ten times as long with filament.

import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, readouts } from "../ui.js";
import { PARTS } from "./resin-slicing.js";

const MOST = 12;

export function mount(root, { printHours }) {
  const part = choice(root, "Part", PARTS, "pot", () => build());
  const count = controls(root).slider("Parts on the plate", { min: 1, max: MOST, value: 4 }, () => show());
  const numbers = readouts(root, { filament: "With filament", resin: "With resin" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Hours to print the same part several times at once", x: "Parts", y: "Hours", format: (v) => digits(v), height: 270 });
  let hours = [];

  function build() {
    hours = printHours(part.value, MOST);
    chart.update({
      series: ["Filament", "Resin"].map((name, i) => ({
        name,
        color: i ? "s2" : "s1",
        points: Array.from({ length: MOST }, (_, n) => [n + 1, hours[2 * n + i]]),
      })),
    });
    show();
  }

  function show() {
    const [filament, resin] = hours.subarray(2 * count.value - 2, 2 * count.value);
    numbers.set({ filament: `${digits(filament)} h`, resin: `${digits(resin)} h` });
    const first = Array.from({ length: MOST }, (_, n) => n + 1).find((n) => hours[2 * n - 2] > hours[2 * n - 1]);
    say(first
      ? `The nozzle has to draw each part, so the time grows with their number. The screen lights them all together. From ${first} ${first === 1 ? "part" : "parts"} on, resin is faster here.`
      : "The nozzle has to draw each part, so the time grows with their number. The screen lights them all together.");
    chart.update({ marker: count.value });
  }

  build();
  return { redraw: () => build(), frame() {} };
}
