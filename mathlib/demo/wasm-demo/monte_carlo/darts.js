// Random points in a square or in a cube. The share inside of the disk or of the ball gives π.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { caption, choice, controls, h, legend, player, readouts, stage } from "../../demos/js/ui.js";
import { Space } from "../linear/space.js";
import { ENOUGH, after, funnel, number, record } from "./run.js";

const SIZES = [1, 2, 3, 4, 5, 10, 20, 50, 100, 200, 500, 1e3, 2e3, 5e3, 1e4, 2e4, 5e4, 1e5, 2e5, 5e5, 1e6];
/** Each one is four times the one before. */
const FOURFOLD = [1000, 4000, 16000, 64000];
const SHOWN = 3000;
const OTHERS = 12;
/** π is `times` the share, and `factor` times the size of the disk or the ball. */
const SHAPES = {
  2: { times: 4, factor: 1, thing: "disk", box: "square" },
  3: { times: 6, factor: 0.75, thing: "ball", box: "cube" },
};

export function mount(root, lib) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const dims = choice(left, "Dimensions", [[2, "2D"], [3, "3D"]], 2, (n) => {
    space.flat = n === 2;
    start();
  });
  const space = new Space(left, "Random points in a box around a disk or a ball");
  space.canvas.classList.add("tall");
  legend(left, [["s1", "Inside"], ["s2", "Outside"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 1.6, onChange: () => change() });
  const row = controls(left);
  const seed = row.slider("Seed", { min: 1, max: 99, value: 1 }, () => start());
  const only = row.toggle("Only the points inside", false, () => draw());

  side.append(h("h3", {}, "How the estimate settles down"));
  const chart = new View(stage(side, "The estimate over the number of points, with a band around it"), { flat: true });
  legend(side, [["s1", "This seed, with its band"], ["muted", "Other seeds"]]);
  const out = readouts(side, { points: "Points", share: "Share inside", pi: "Estimate of π", band: "Give or take" });
  const cells = FOURFOLD.map(() => h("td"));
  side.append(h("h3", {}, "Four times the points, half the error"), h("div", { class: "table-wrap" }, h("table", { class: "rows numbers" },
    h("tr", {}, h("th", { scope: "row" }, "Points"), ...FOURFOLD.map((n) => h("td", {}, number(n)))),
    h("tr", {}, h("th", { scope: "row" }, "Give or take"), ...cells))));

  let run = null;
  let others = [];

  function start() {
    const d = dims.value;
    run = record(lib, "ball", d, seed.value, { sizes: [...SIZES, ...FOURFOLD], most: SIZES.at(-1), keep: SHOWN });
    others = Array.from({ length: OTHERS }, (_, i) => record(lib, "ball", d, 100 + i, { most: 1e5 }));
    FOURFOLD.forEach((n, i) => (cells[i].textContent = (2 * SHAPES[d].factor * after(run, n).error).toFixed(3)));
    const reach = d === 2 ? 0.86 : 1;
    space.aim([-1, 1].map((s) => Array(d).fill(s * reach)), { least: reach });
    change();
  }

  const count = () => (steps.step ? SIZES[steps.step - 1] : 0);

  function change() {
    if (!run) return;
    const n = count();
    const { times, factor, thing, box } = SHAPES[dims.value];
    if (!n) {
      out.set({ points: 0, share: "–", pi: "–", band: "–" });
      say(`Throw points blindly into the ${box}. Some land in the ${thing}, and some beside it. The larger the ${thing}, the more often it is hit.`);
      return draw();
    }
    const { average, estimate, error } = after(run, n);
    const [pi, band] = [factor * estimate, 2 * factor * error];
    out.set({
      points: number(n), share: `${(100 * average).toFixed(n < 1000 ? 0 : 2)}%`, pi: pi.toFixed(n < 1000 ? 2 : 4), band: n < ENOUGH ? "–" : band.toFixed(n < 1000 ? 2 : 4),
    });
    const inside = Math.round(average * n);
    const caught = Math.abs(pi - Math.PI) <= band ? "π is in the band." : "This time, π is outside of the band. That happens in about 5 of 100 runs.";
    say(
      n <= 5 ? point(n, thing) + (n > 1 ? ` Now ${inside} of ${n} are inside.` : "")
        : n <= 100 ? `${inside} of ${n} points are inside. ${times} times this share is ${pi.toFixed(2)}. The band says how sure that is: with so few points, not very.`
          : `${times} × ${average.toFixed(4)} = ${pi.toFixed(4)}, give or take ${band.toFixed(4)}. ${caught}${n > SHOWN ? ` The picture shows only the first ${number(SHOWN)} points.` : ""}`,
    );
    draw();
  }

  /** Point number `n`, and how to see where it is. */
  function point(n, thing) {
    const names = ["x", "y", "z"].slice(0, dims.value);
    const place = run.points[n - 1];
    const sum = names.reduce((s, _, i) => s + place[i] ** 2, 0);
    const values = names.map((name, i) => `${name} = ${place[i].toFixed(2).replace("-", "−")}`).join(", ");
    return `Point ${n}: ${values}. So ${names.map((name) => `${name}²`).join(" + ")} = ${sum.toFixed(2)}. That is ${sum <= 1 ? `at most 1, so it is in the ${thing}` : "more than 1, so it is outside"}.`;
  }

  function draw() {
    const n = count();
    const { view, flat } = space;
    space.start();
    if (flat) {
      space.polygon([[-1, -1], [1, -1], [1, 1], [-1, 1]], { fill: fade(colors.s2, 0.07), stroke: colors.muted, width: 2, lift: -20 });
      const round = Array.from({ length: 120 }, (_, i) => [Math.cos((i * Math.PI) / 60), Math.sin((i * Math.PI) / 60)]);
      space.polygon(round, { fill: mix(colors.stage, colors.s1, 0.12), stroke: colors.s1, width: 2, lift: -10 });
    } else {
      space.cube([0, 0, 0], 1);
      view.ball([0, 0, 0], 1, colors.s1, { alpha: 0.17 });
    }
    const radius = n <= 10 ? 5.5 : n <= 100 ? 4 : n <= 1000 ? 2.6 : 1.7;
    run.points.slice(0, n).forEach((place, i) => {
      const inside = place.at(-1) === 1;
      if (only.checked && !inside) return;
      const [x, y, depth] = view.project(flat ? [place[0], place[1], 0] : [place[0], place[2], -place[1]]);
      const color = inside ? colors.s1 : colors.s2;
      const newest = i === n - 1 && n <= 5;
      // In space, the points at the back are paler.
      const paint = flat ? color : mix(color, colors.stage, Math.max(0, Math.min(0.6, 0.3 - 0.3 * depth)));
      view.push(depth, (c) => {
        c.beginPath();
        c.arc(x, y, newest ? 7.5 : radius, 0, 7);
        c.fillStyle = paint;
        c.fill();
        if (!newest) return;
        c.lineWidth = 2;
        c.strokeStyle = colors.ink;
        c.stroke();
      });
      if (newest) space.line(place.slice(0, -1).fill(0), place.slice(0, -1), colors.ink, 1.6, { dash: [5, 4], lift: 5 });
    });
    space.finish();
    funnel(chart, { run, others, n, half: 0.6, factor: SHAPES[dims.value].factor, name: "π" });
    chart.dirty = false;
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
