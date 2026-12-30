// An integral as an average height: under a curve in 2D, under a hilly roof in 3D.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { caption, choice, controls, h, legend, player, readouts, stage } from "../../demos/js/ui.js";
import { Space } from "../linear/space.js";
import { ENOUGH, after, funnel, number, record } from "./run.js";

const SIZES = [1, 2, 4, 8, 16, 32, 64, 128, 512, 2048, 8192, 32768];
const SHOWN = 256;
const FUNCTIONS = [["hill", "Hill"], ["waves", "Waves"], ["peak", "Narrow peak"]];
const [WIDE, DEEP] = [3, 2];
/** The curve in 2D is the cut through the roof at this place. */
const CUT = 1;

export function mount(root, lib) {
  const bar = h("div", { class: "monte-bar" });
  const [left, side] = [h("div"), h("div")];
  root.append(bar, h("div", { class: "main-side" }, left, side));
  const kind = choice(bar, "Function", FUNCTIONS, "hill", () => start());
  const dims = choice(bar, "Dimensions", [[2, "2D"], [3, "3D"]], 2, (n) => {
    space.flat = n === 2;
    start();
  });
  const space = new Space(left, "Pins at random places under a curve or a roof, and their average height");
  space.canvas.classList.add("tall");
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 1.8, onChange: () => change() });
  const seed = controls(left).slider("Seed", { min: 1, max: 99, value: 1 }, () => start());
  side.append(h("h3", {}, "How the estimate settles down"));
  const chart = new View(stage(side, "The estimate over the number of points, with a band around it"), { flat: true });
  legend(side, [["s1", "This seed, with its band"], ["muted", "Other seeds"]]);
  const out = readouts(side, { points: "Points", average: "Average height", estimate: "Estimate", band: "Give or take", truth: "True value" });

  let run = null;
  let others = [];

  const value = (x, y) => lib.monteCarloFunction(kind.value, x, y);
  const count = () => (steps.step ? SIZES[steps.step - 1] : 0);
  /** A place with a height, for the flat picture or the one in space. */
  const at = (x, y, height) => (space.flat ? [x, height] : [x, y, height]);

  function start() {
    // The curve has one input, and the roof has two.
    const inputs = dims.value - 1;
    run = record(lib, kind.value, inputs, seed.value, { sizes: SIZES, most: SIZES.at(-1), keep: SHOWN });
    others = Array.from({ length: 12 }, (_, i) => record(lib, kind.value, inputs, 100 + i, { most: SIZES.at(-1) }));
    space.aim([at(0.12, 0.3, -0.12), at(WIDE - 0.12, DEEP - 0.3, 1.95)], { least: 0.5 });
    change();
  }

  function change() {
    if (!run) return;
    const n = count();
    const [size, roof] = space.flat ? ["area under the curve", "curve"] : ["volume under the roof", "roof"];
    out.set({ points: number(n), truth: run.truth.toFixed(3) });
    if (!n) {
      out.set({ average: "–", estimate: "–", band: "–" });
      say(`How large is the ${size}? Pick random places on the floor and measure the height there.`);
      return draw();
    }
    const { average, estimate, error } = after(run, n);
    const percent = `${((200 * error) / estimate).toFixed(1)}%`;
    out.set({ average: average.toFixed(3), estimate: estimate.toFixed(3), band: n < ENOUGH ? "–" : percent });
    const box = `${space.flat ? "3" : "3 × 2"} × ${average.toFixed(n < 200 ? 2 : 3)} = ${estimate.toFixed(n < 200 ? 2 : 3)}`;
    say(
      n === 1 ? `One pin, ${average.toFixed(2)} high. If the ${roof} were as high everywhere, the ${size} would be ${box}.`
        : n < 200 ? `${n} pins with an average height of ${average.toFixed(2)}. A ${space.flat ? "rectangle" : "box"} of this height is as large as ${box}. That is the estimate.`
          : `${number(n)} pins give ${box}, give or take ${percent}. ${kind.value === "peak" ? "Most pins miss the narrow peak, and a few count a lot. So the percent is larger than for the other functions." : "Pick the narrow peak and compare the percent."}${n > SHOWN ? ` The picture shows the first ${SHOWN} pins.` : ""}`,
    );
    draw();
  }

  function draw() {
    const n = count();
    const average = n ? after(run, n).average : null;
    space.start();
    if (space.flat) curve(average);
    else roof(average);
    const thin = n > 40;
    for (const point of run.points.slice(0, n)) {
      const [x, y, height] = space.flat ? [point[0], CUT, point[1]] : point;
      space.line(at(x, y, 0), at(x, y, height), fade(colors.s1, thin ? 0.45 : 0.9), thin ? 1.2 : 2.4, { lift: 0.02 });
      space.dot(at(x, y, height), colors.s1, { radius: thin ? 2.6 : 5, lift: 0.04 });
    }
    space.finish();
    funnel(chart, { run, others, n, half: space.flat ? 1.2 : 1.8, name: "True value" });
    chart.dirty = false;
  }

  function curve(average) {
    const line = Array.from({ length: 151 }, (_, i) => [(WIDE * i) / 150, value((WIDE * i) / 150, CUT)]);
    space.polygon([[0, 0], ...line, [WIDE, 0]], { fill: fade(colors.ink, 0.09), lift: -5 });
    for (let i = 1; i < line.length; i++) space.line(line[i - 1], line[i], colors.ink, 2.6, { lift: 0.01 });
    space.line([0, 0], [WIDE, 0], colors.muted, 1.6);
    for (const x of [0, 1, 2, 3]) space.label(space.pixel([x, 0], 0, 14), String(x), colors.muted, true);
    if (average === null) return;
    space.polygon([[0, 0], [WIDE, 0], [WIDE, average], [0, average]], { fill: fade(colors.s2, 0.16), stroke: colors.s2, width: 2.4 });
    space.label(space.pixel([WIDE, average], -34, -13), "Average", colors.s2);
  }

  function roof(average) {
    const [n, m] = [36, 24];
    const place = (i, j) => [(WIDE * i) / n, (DEEP * j) / m];
    const corner = (i, j) => [...place(i, j), value(...place(i, j))];
    for (let j = 0; j < m; j++) {
      for (let i = 0; i < n; i++) {
        const four = [corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)];
        // One side of each hill is brighter, so that the shape can be seen.
        const tilt = Math.max(-1, Math.min(1, ((four[1][2] - four[0][2]) * n) / WIDE / 1.8));
        space.polygon(four, { fill: fade(mix(colors.muted, tilt > 0 ? "#ffffff" : "#000000", 0.5 * Math.abs(tilt)), 0.45) });
      }
    }
    const floor = (height) => [[0, 0, height], [WIDE, 0, height], [WIDE, DEEP, height], [0, DEEP, height]];
    space.polygon(floor(0), { fill: fade(colors.ink, 0.07), stroke: colors.muted, lift: -20 });
    if (average === null) return;
    // The lid of the box comes in pieces, so that hills can stand in front of it and behind it.
    const [p, q] = [12, 8];
    const lid = (i, j) => [(WIDE * i) / p, (DEEP * j) / q, average];
    for (let j = 0; j < q; j++) for (let i = 0; i < p; i++) space.polygon([lid(i, j), lid(i + 1, j), lid(i + 1, j + 1), lid(i, j + 1)], { fill: fade(colors.s2, 0.3) });
    space.polygon(floor(average), { stroke: colors.s2, width: 2.4, lift: 0.05 });
    for (const [x, y, z] of floor(average)) space.line([x, y, 0], [x, y, z], colors.s2, 1.6);
  }

  start();
  steps.setMax(SIZES.length);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (space.tick(dt) || chart.dirty) draw();
    },
  };
}
