// A beam that only the neural optimizer moves, next to the numbers inside the network.

import { Beams, drawBeam } from "../beam.js";
import { Stopwatch, caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, fade } from "../view.js";
import { drawMatrix } from "../matrix.js";
import { length, sub } from "../math.js";

const STIFFNESS = [1e5, 2e5, 4e5, 1e6];
const STAGES = [
  ["inputs", 9, "Forces and last step"],
  ["encoded", 32, "Features of each vertex"],
  ["mixed", 32, "After asking neighbors"],
  ["direction", 3, "Step"],
];

export function mount(root, { SoftLab }) {
  const layout = h("div", { class: "main-side" });
  root.append(layout);
  const [left, right] = [layout.appendChild(h("div")), layout.appendChild(h("div"))];
  const beams = new Beams(SoftLab, ["neural", "vbd"], { substeps: 2, iterations: 8 });
  const view = new View(stage(left, "A beam that swings, solved by the neural optimizer. You can pull it."), { fit: [0.95, 0.8], target: [0, -0.12, 0], yaw: 0.5, pitch: 0.2 });
  beams.grabbable(view, 0);
  legend(left, [["s3", "Moved by NeDO"], ["ink", "Same beam, moved by VBD"]]);

  right.append(h("h3", {}, "Inside the network, right now"));
  const network = h("div", { class: "network" });
  right.append(network);
  const cells = STAGES.map(([name, columns, text]) => {
    const canvas = h("canvas", { role: "img", "aria-label": `${text}: ${columns} values for each of the 63 vertices` });
    network.append(h("figure", { style: `flex: ${Math.max(columns, 7)} 1 0` }, canvas, h("figcaption", {}, text)));
    return { name, columns, canvas };
  });
  const numbers = readouts(right, { apart: "Largest distance to VBD", time: "Time per step" });
  const say = caption(root);
  say("Pull the beam with the pointer. Each row on the right is one vertex: red is negative, blue is positive.");
  const bar = controls(root);
  const stiffness = bar.slider("Stiffness", { min: 0, max: STIFFNESS.length - 1, value: 1, format: (i) => `${digits(STIFFNESS[i] / 1000)} kPa` }, () => restart());
  const compare = bar.toggle("Show VBD", true);
  bar.button("Shake it", () => beams.shake());
  bar.button("Start again", () => restart());
  const watch = new Stopwatch();

  function restart() {
    beams.restart(STIFFNESS[stiffness.value]);
    watch.value = 0;
  }

  /** Shows what the network computes in the third iteration of the next step. */
  function look() {
    const lab = beams.labs[0];
    lab.iterate(2);
    const values = lab.neural();
    for (const { name, columns, canvas } of cells) drawMatrix(canvas, values[name], columns);
    values.free();
  }

  restart();
  let turn = 0;
  return {
    frame(dt) {
      const steps = beams.advance(dt, (run, i) => (i === 0 ? watch.run(run) : run()));
      if (steps && turn++ % 3 === 0) look();
      const [mine, other] = beams.points;
      view.clear();
      drawBeam(view, mine, beams.surface, colors.s3, { wall: colors.shape, edge: colors.stage });
      if (compare.checked) {
        // The four long edges and the end of the VBD beam.
        for (const edge of [0, 14, 42, 56]) view.path(other.slice(edge, edge + 7), fade(colors.ink, 0.75), 1.4, { lift: 4, dash: [5, 4] });
        view.path([6, 20, 62, 48, 6].map((i) => other[i]), fade(colors.ink, 0.75), 1.4, { lift: 4, dash: [5, 4] });
      }
      if (beams.held) view.dot(mine[beams.held.vertex], 6, colors.ink, { lift: 5 });
      view.flush();
      const apart = Math.max(...mine.map((p, i) => length(sub(p, other[i]))));
      numbers.set({ apart: `${digits(1000 * apart, 2)} mm`, time: `${digits(watch.value, 2)} ms` });
    },
  };
}
