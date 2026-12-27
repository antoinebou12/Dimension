// Three equal pucks turn in place. They touch the table with a point, with the whole face or with the
// rim, and friction stops them at different times.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, h, legend, stage } from "../ui.js";
import { groups } from "../fields.js";

/** Radians per second at the start, and seconds in the chart. */
const START = 30;
const SECONDS = 5;
/** A moment at which the rim rests and the face still turns, for people who want no motion. */
const MOMENT = 1.6;

/**
 * The pucks in the order of the numbers from Rust. `arrows` has the radius and the number of arrows on
 * each circle. An arrow stands for a twelfth of the weight. On the face, 3 of them belong to the inner
 * quarter of the area and 9 to the rest, each at the mean lever of its part. All 12 together then have
 * the lever of the whole face, 2/3.
 */
const PUCKS = [
  { id: "point", name: "Point", row: "On a point", color: "muted", arrows: [] },
  { id: "face", name: "Face", row: "On its face", color: "s1", arrows: [[1 / 3, 3], [7 / 9, 9]] },
  { id: "rim", name: "Rim", row: "On its rim", color: "s2", arrows: [[1, 12]] },
];
/** Distance between the middles, for pucks with a radius of 1. */
const APART = 2.35;
const ARROW = 0.36;

export function mount(root, { frictionSpin }) {
  const table = stage(root, "Three pucks from above, with the area that touches the table and the friction on it", "low");
  const chart = stage(root, "Spin of the three pucks from the start to the stop", "low");
  chart.style.marginTop = "0.75rem";
  legend(root, [["muted", "Touches the table with a point"], ["s1", "With its whole face"], ["s2", "With its rim"], ["s3", "Friction: each arrow for a twelfth of the weight"]]);
  const say = caption(root);
  const bar = controls(root);
  const play = bar.button("Pause", () => {
    if (!playing && time >= SECONDS) time = 0;
    playing = !playing;
    dirty = true;
  });
  play.style.minWidth = "4.6rem";
  bar.button("Start again", () => restart());
  const clock = bar.slider("Time", { min: 0, max: SECONDS, step: 0.01, value: 0, format: (v) => `${v.toFixed(2)} s` }, (v) => {
    time = v;
    playing = false;
    dirty = true;
  });
  const friction = bar.slider("Friction μ", { min: 0.05, max: 0.4, step: 0.01, value: 0.1, format: (v) => v.toFixed(2) }, () => (calm ? (dirty = true) : restart()));

  const cell = (id, name) => h("td", { "data-value": `${id}-${name}` }, "–");
  const cells = PUCKS.map(({ id }) => ["speed", "lost", "stop"].map((name) => cell(id, name)));
  root.append(h("table", { class: "shares" },
    h("thead", {}, h("tr", {}, ...["", "Spin", "Energy lost", "Stops after"].map((name) => h("th", { scope: "col" }, name)))),
    h("tbody", {}, ...PUCKS.map(({ row }, i) => h("tr", {}, h("th", { scope: "row" }, row), ...cells[i])))));

  const view = new View(table, { flat: true, target: [0, -0.12, 0], fit: [APART + 1.12, 1.35] });
  const plot = new View(chart, { flat: true });
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  // One time for all pucks. Rust computes the state for it directly, so it may also go backward.
  let time = calm ? MOMENT : 0;
  let playing = !calm;
  let dirty = true;

  function restart() {
    time = 0;
    playing = !calm;
    dirty = true;
  }

  const pucks = (at) =>
    groups(frictionSpin(friction.value, START, at), 5).map(([angle, speed, lost, stops, stop]) => ({ angle, speed, lost, stop: stops ? stop : null }));

  function write(now) {
    now.forEach(({ speed, lost, stop }, i) => {
      const texts = [`${speed.toFixed(1)} rad/s`, `${lost.toFixed(2)} J`, stop === null ? "never" : `${stop.toFixed(2)} s`];
      texts.forEach((text, k) => {
        if (cells[i][k].textContent !== text) cells[i][k].textContent = text;
      });
    });
    const [, face, rim] = now;
    say(rim.speed
      ? "Friction is equally strong on the face and on the rim: twelve arrows of the same length. But on the rim, all of them pull far away from the middle, so they have a longer lever."
      : face.speed
        ? "The puck on its rim has stopped. On the face, some of the friction acts close to the middle, where its lever is short, so this puck still turns."
        : `Both have stopped, and friction turned the same ${face.lost.toFixed(2)} J of each into heat. A point in the middle has no lever at all, so the third puck goes on.`);
    clock.value = time;
    const label = playing ? "Pause" : "Play";
    if (play.textContent !== label) play.textContent = label;
  }

  function disc([x, y], radius, { fill, stroke, width = 1.5 }) {
    const [px, py, z, k] = view.project([x, y, 0]);
    view.push(z, (c) => {
      c.beginPath();
      c.arc(px, py, radius * k, 0, 7);
      if (fill) {
        c.fillStyle = fill;
        c.fill();
      }
      if (stroke) {
        c.strokeStyle = stroke;
        c.lineWidth = width;
        c.stroke();
      }
    });
  }

  function drawPucks(now) {
    view.clear();
    PUCKS.forEach(({ id, name, color, arrows }, i) => {
      const x = APART * (i - 1);
      const { angle, speed } = now[i];
      // The puck is transparent, so the area below it is visible.
      disc([x, 0], 1, { fill: fade(colors.shape, 0.3), stroke: colors.muted });
      if (id === "face") disc([x, 0], 1, { fill: fade(colors[color], 0.28) });
      if (id === "rim") disc([x, 0], 0.96, { stroke: fade(colors[color], 0.75), width: 0.08 * view.scale });
      view.line([x, 0, 0], [x + 0.9 * Math.cos(angle), 0.9 * Math.sin(angle), 0], colors.ink, 3);
      if (id === "point") view.dot([x, 0, 0], 5, colors[color]);
      // A puck at rest needs no friction.
      for (const [radius, count] of speed ? arrows : []) {
        for (let k = 0; k < count; k++) {
          const turn = (2 * Math.PI * (k + 0.5)) / count;
          const [cos, sin] = [Math.cos(turn), Math.sin(turn)];
          const pull = [Math.sign(speed) * sin * ARROW, -Math.sign(speed) * cos * ARROW, 0];
          view.arrow([x + radius * cos - pull[0] / 2, radius * sin - pull[1] / 2, 0], pull, colors.s3, 2.2);
        }
      }
      view.text([x, -1.32, 0], name, { dx: 0, dy: 0, align: "center" });
    });
    view.flush();
  }

  function drawChart(now) {
    plot.clear();
    const axes = new Plot(plot, { x: [0, SECONDS], y: [0, 1.1 * START], box: [44, 26, -16, -38] });
    axes.axes({ x: "Seconds", y: "Spin in radians per second" });
    const end = pucks(SECONDS);
    PUCKS.forEach(({ color }, i) => {
      const { stop, speed } = end[i];
      const corner = stop !== null && stop < SECONDS ? [[stop, 0]] : [];
      axes.line([[0, START], ...corner, [SECONDS, speed]], colors[color], 2.5);
    });
    axes.line([[time, 0], [time, 1.1 * START]], colors.muted, 1.5, [6, 5]);
    PUCKS.forEach(({ color }, i) => axes.dot([time, now[i].speed], 5, colors[color]));
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (playing) {
        time = Math.min(SECONDS, time + dt);
        playing = time < SECONDS;
        dirty = true;
      }
      if (dirty || view.dirty || plot.dirty) {
        const now = pucks(time);
        write(now);
        drawPucks(now);
        drawChart(now);
      }
      dirty = view.dirty = plot.dirty = false;
    },
  };
}
