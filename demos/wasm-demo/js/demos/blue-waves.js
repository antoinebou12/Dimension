// Three ways to spread points, and which waves are in them.

import { View, colors } from "../view.js";
import { strength } from "../fields.js";
import { Pixels } from "../pixels.js";
import { lineChart } from "../chart.js";
import { caption, choice, h, stage } from "../ui.js";

const KINDS = {
  chance: ["By chance", "Every place is as likely as any other. There are clumps and holes of all sizes, so waves of all lengths are in the picture.", "s2"],
  jitter: ["One in each square", "A grid of 32 × 32 squares with one random place in each. That is better, but two neighbors can still meet at a border.", "s3"],
  blue: ["Blue noise", "The middle is empty: there are no long waves, so no clumps and no large gaps. The strong ring stands for the usual distance between neighbors.", "s1"],
};
/** Repetitions across the square from −80 to 79. */
const SIDE = 160;
/** This much more than chance gets the strongest color. */
const STRONG = 3;

export function mount(root, { bluePoints, blueWaves, blueRings }) {
  const kind = choice(root, "Points", Object.entries(KINDS).map(([id, [name]]) => [id, name]), "blue", () => tell());
  const say = caption(root);
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div", {}, h("h3", {}, "The points")), h("div", {}, h("h3", {}, "Their waves"))];
  pair.append(left, right);
  const view = new View(stage(left, "About a thousand points in a square", "square"), { flat: true, target: [0.5, 0.5, 0], fit: [0.5, 0.5] });
  const waves = new View(stage(right, "The strength of each wave. Long waves are in the middle and short ones at the edge.", "square"), { flat: true });
  const chart = lineChart(root, { title: "Strength of the waves, compared with points by chance", x: "Repetitions across the square", y: "Strength", height: 220 });
  const known = {};
  let theme = "";

  function tell() {
    say(KINDS[kind.value][1]);
    view.dirty = true;
  }

  function load(id) {
    const points = bluePoints(id, 1);
    const power = blueWaves(points, SIDE);
    known[id] = { points, power, rings: Array.from(blueRings(power, SIDE)) };
    chart.update({ series: Object.entries(KINDS).filter(([other]) => known[other]).map(([other, [name, , color]]) => ({ name, color, points: known[other].rings.map((y, x) => [x, y]).slice(1) })) });
  }

  function draw() {
    const { points, power } = known[kind.value];
    view.clear();
    const c = view.context;
    c.fillStyle = colors.ink;
    c.beginPath();
    for (let i = 0; i < points.length; i += 2) {
      const [x, y] = view.project([points[i], points[i + 1], 0]);
      c.moveTo(x + 2, y);
      c.arc(x, y, 2, 0, 7);
    }
    c.fill();
    waves.clear();
    const palette = strength();
    const middle = (SIDE / 2) * SIDE + SIDE / 2;
    const pixels = new Pixels(SIDE, SIDE).paint((i) => {
      // The middle only counts the points.
      const slot = i === middle ? 0 : 3 * Math.round(255 * Math.min(1, power[i] / STRONG));
      return [palette[slot], palette[slot + 1], palette[slot + 2]];
    });
    pixels.draw(waves.context, 0, 0, waves.width, waves.height);
  }

  tell();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      // One kind for each picture, so that the page does not freeze at the start.
      const next = [kind.value, ...Object.keys(KINDS)].find((id) => !known[id]);
      if (next) load(next);
      if (view.dirty || waves.dirty || theme !== colors.stage) draw();
      theme = colors.stage;
      view.dirty = waves.dirty = false;
    },
  };
}
