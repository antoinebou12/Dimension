// Three equal sheets of jelly fly to the right and wobble. One has no damping, one flies through a
// thick liquid, and in the last one neighbors even out their velocities.

import { View, colors } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, h, readouts, stage } from "../ui.js";
import { film } from "../film.js";
import { Copies, drawSheet } from "../damping-film.js";

const SECONDS = 5;
/** A moment at which the wobble is gone and the drag is far behind, for people who want no motion. */
const MOMENT = 3;
/** Meters per second at the start. */
const FLIGHT = 0.5;
const COPIES = [
  { id: "none", name: "No damping", color: "muted" },
  { id: "drag", name: "Drag", color: "s2" },
  { id: "neighbors", name: "Neighbors", color: "s1" },
];
/** Height of a lane in meters. */
const LANE = 0.6;

export function mount(root, { DampingFilm }) {
  const canvas = stage(root, "Three sheets of jelly fly from left to right, one below the other. A dashed line shows where they would be without any force.");
  const pair = h("div", { class: "pair" });
  pair.style.marginTop = "0.75rem";
  root.append(pair);
  const [left, right] = [
    stage(pair, "Speed of the center of mass of the three sheets over time", "low"),
    stage(pair, "Kinetic energy of the wobble of the three sheets over time", "low"),
  ];
  const say = caption(root);
  const bar = controls(root);
  const time = film(bar, { seconds: SECONDS, still: MOMENT });
  const strength = bar.slider("Damping between neighbors", { min: 0, max: 0.1, step: 0.005, value: 0.02, format: (v) => `${digits(v)} N·s/m` }, () => restart());
  const waves = bar.slider("Half waves in the ripple", { min: 2, max: 12, step: 2, value: 4 }, () => restart());

  const cell = (id, name) => h("td", { "data-value": `${id}-${name}` }, "–");
  const cells = COPIES.map(({ id }) => ["speed", "behind", "wobble"].map((name) => cell(id, name)));
  const swatch = (color) => h("i", { class: "key", style: `background: var(--${color})` });
  root.append(h("table", { class: "shares" },
    h("thead", {}, h("tr", {}, ...["", "Speed in m/s", "Behind in cm", "Wobble in %"].map((name) => h("th", { scope: "col" }, name)))),
    h("tbody", {}, ...COPIES.map(({ name, color }, i) => h("tr", {}, h("th", { scope: "row" }, swatch(color), name), ...cells[i])))));
  const numbers = readouts(root, { rate: "Drag that calms this ripple equally fast at first" });

  const view = new View(canvas, { flat: true, target: [0.5 * FLIGHT * SECONDS, 0.02, 0], fit: [0.5 * FLIGHT * SECONDS + 0.62, 1.6 * LANE] });
  const [speeds, wobbles] = [new View(left, { flat: true }), new View(right, { flat: true })];
  const copies = new Copies(DampingFilm, COPIES.map(({ id }) => id));
  let dirty = true;

  function restart() {
    // Longer ripples are softer, so they need less speed for the same height.
    copies.start({ stiffness: 20, strength: strength.value, waves: waves.value, size: Math.min(1.2, 0.3 + 0.15 * waves.value), flight: FLIGHT, spin: 0 });
    numbers.set({ rate: `${digits(copies.rate, 3)} per second` });
    time.again();
  }

  function write(now) {
    const line = FLIGHT * time.time;
    now.forEach(({ speed, center, energy }, i) => {
      // Rounding must not write a minus in front of a zero.
      const behind = Math.max(0, line - center);
      const texts = [speed.toFixed(3), (100 * behind).toFixed(1), (100 * energy).toFixed(1)];
      texts.forEach((text, k) => {
        if (cells[i][k].textContent !== text) cells[i][k].textContent = text;
      });
    });
    const [, drag, neighbors] = now;
    const lost = Math.round(100 * (1 - drag.speed / FLIGHT));
    say(!strength.value
      ? "Without any damping, all three do the same. The energy of the wobble goes back and forth between the motion and the springs."
      : lost < 50
        ? "All three start with the same motion. Look at the dots: they are the centers of mass, and the dashed line is where a body without forces would be."
        : `The drag has taken ${lost} % of the flight. The neighbors only pass velocity on to each other, so ${neighbors.energy < 0.1 ? "the wobble is gone, and" : "the wobble fades, but"} the center is still on the line.`);
  }

  function drawFlight(now) {
    view.clear();
    const line = FLIGHT * time.time;
    view.line([line, 1.45 * LANE, 0], [line, -1.55 * LANE, 0], colors.ink, 1.5, { dash: [6, 5], lift: 1 });
    COPIES.forEach(({ name, color }, i) => {
      const y = LANE * (1 - i) - 0.06;
      drawSheet(view, now[i], [0, y], colors[color]);
      view.dot([now[i].center, y, 0], 6, colors.ink, { lift: 2 });
      view.text([-0.56, y + 0.29, 0], name, { dx: 0, dy: 0 });
    });
    view.flush();
  }

  function drawChart(chart, now, name, key, top, below = 2.5) {
    chart.clear();
    const axes = new Plot(chart, { x: [0, SECONDS], y: [0, 1.12 * top], box: [48, 26, -16, -38] });
    axes.axes({ x: "Seconds", y: name });
    COPIES.forEach(({ color }, i) => axes.line(now[i].past.map((past) => [past.time, past[key]]), colors[color], i ? 2.5 : below));
    axes.line([[time.time, 0], [time.time, 1.12 * top]], colors.muted, 1.5, [6, 5]);
    COPIES.forEach(({ color }, i) => axes.dot([time.time, now[i][key]], 5, colors[color]));
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      // `tick` comes first, because it also moves the time.
      if (time.tick(dt) || dirty || view.dirty || speeds.dirty || wobbles.dirty) {
        const now = copies.at(time.time);
        write(now);
        drawFlight(now);
        drawChart(speeds, now, "Speed of the center in m/s", "speed", FLIGHT, 5);
        drawChart(wobbles, now, "Kinetic energy of the wobble, 1 at the start", "motion", 1);
      }
      dirty = view.dirty = speeds.dirty = wobbles.dirty = false;
    },
  };
}
