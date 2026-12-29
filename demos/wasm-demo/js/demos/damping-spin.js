// Three equal sheets of jelly turn and wobble. Neighbors that even out their whole velocities also stop
// the spin. Neighbors that only look at the length of their spring do not.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, readouts, stage } from "../ui.js";
import { film } from "../film.js";
import { Copies, drawSheet } from "../damping-film.js";

const SECONDS = 5;
const MOMENT = 2.2;
const COPIES = [
  { id: "none", name: "No damping", color: "muted" },
  { id: "neighbors", name: "Neighbors", color: "s1" },
  { id: "lengths", name: "Along springs", color: "s3" },
];
/** Distance between the sheets in meters. */
const APART = 1.12;

export function mount(root, { DampingFilm }) {
  const canvas = stage(root, "Three sheets of jelly turn next to each other. A dashed line shows the angle of the one without damping.", "low");
  const chart = stage(root, "Spin of the three sheets over time", "low");
  chart.style.marginTop = "0.75rem";
  const say = caption(root);
  const bar = controls(root);
  const time = film(bar, { seconds: SECONDS, still: MOMENT });
  const strength = bar.slider("Damping between neighbors", { min: 0, max: 0.1, step: 0.005, value: 0.05, format: (v) => `${digits(v)} N·s/m` }, () => restart());
  const numbers = readouts(root, { none: "Spin left without damping", neighbors: "With neighbors", lengths: "Along springs" });

  const view = new View(canvas, { flat: true, target: [0, 0.05, 0], fit: [1.5 * APART + 0.04, 0.66] });
  const plot = new View(chart, { flat: true });
  const copies = new Copies(DampingFilm, COPIES.map(({ id }) => id));
  let dirty = true;

  function restart() {
    copies.start({ stiffness: 120, strength: strength.value, waves: 4, size: 0.9, flight: 0, spin: 2.5 });
    time.again();
  }

  function write(now) {
    const [none, neighbors, lengths] = now.map(({ spin }) => `${(100 * spin).toFixed(1)} %`);
    numbers.set({ none, neighbors, lengths });
    say(!strength.value
      ? "Without any damping, all three do the same."
      : now[1].spin > 0.7
        ? "All three start with the same spin and the same ripple. The dashed line follows the sheet without damping."
        : "In a body that turns, neighbors have different velocities. The blue sheet evens them out, and so it loses its spin. The green one only feels springs that get longer or shorter. A pure turn does not change any length.");
  }

  function drawSheets(now) {
    view.clear();
    COPIES.forEach(({ name, color }, i) => {
      const x = APART * (i - 1);
      const line = (angle, size) => [-size, size].map((s) => [x + s * Math.cos(angle), s * Math.sin(angle), 0]);
      drawSheet(view, now[i], [x - now[i].center, 0], colors[color]);
      if (i) view.line(...line(now[0].angle, 0.52), colors.ink, 1.5, { dash: [6, 5], lift: 1 });
      view.line(...line(now[i].angle, 0.36), colors.ink, 3, { lift: 1 });
      view.dot([x, 0, 0], 5, colors.ink, { lift: 2 });
      view.text([x, 0.6, 0], name, { dx: 0, dy: 0, align: "center" });
    });
    view.flush();
  }

  function drawChart(now) {
    plot.clear();
    const axes = new Plot(plot, { x: [0, SECONDS], y: [0, 1.12], box: [48, 26, -16, -38] });
    axes.axes({ x: "Seconds", y: "Spin, 1 at the start" });
    COPIES.forEach(({ color }, i) => axes.line(now[i].past.map((past) => [past.time, past.spin]), colors[color], i ? 2.5 : 5));
    axes.line([[time.time, 0], [time.time, 1.12]], colors.muted, 1.5, [6, 5]);
    COPIES.forEach(({ color }, i) => axes.dot([time.time, now[i].spin], 5, colors[color]));
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (time.tick(dt) || dirty || view.dirty || plot.dirty) {
        const now = copies.at(time.time);
        write(now);
        drawSheets(now);
        drawChart(now);
      }
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
