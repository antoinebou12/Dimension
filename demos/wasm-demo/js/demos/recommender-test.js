// The average error of each method: every rating is hidden once and guessed from the others.

import { lineChart } from "../chart.js";
import { FOOD, STARS, TAGS } from "../food.js";
import { readouts } from "../ui.js";

const METHODS = [["people", "Similar people", "s1"], ["things", "Similar ratings", "s2"], ["tags", "Same tags", "s3"]];
const COUNTS = [1, 2, 3, 4, 5, 6, 7];

export function mount(root, { Recommender }) {
  const tool = new Recommender(FOOD.length, STARS.flat(), Float64Array.from(TAGS.flat()));
  const simple = tool.error("average", 1);
  const series = METHODS.map(([method, name, color]) => ({ name, color, points: COUNTS.map((count) => [count, tool.error(method, count)]) }));
  tool.free();
  const stars = (v) => `${v.toFixed(2)} stars`;
  const numbers = readouts(root, { average: "Average of the food", ...Object.fromEntries(METHODS.map(([method, name]) => [method, `${name}, best`])) });
  numbers.set({
    average: stars(simple),
    ...Object.fromEntries(METHODS.map(([method], i) => [method, stars(Math.min(...series[i].points.map((p) => p[1])))])),
  });
  lineChart(root, { title: "Average error", x: "Most neighbors", y: "Stars", format: (v) => v.toFixed(2) }).update({
    series: [...series, { name: "Average of the food", quiet: true, points: COUNTS.map((count) => [count, simple]) }],
  });
  return {};
}
