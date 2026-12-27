// Two strips of cloth hang side by side. One has links of Jakobsen, the other one links with a
// compliance. Their stretch depends on the number of rounds, or it does not.

import { View, colors } from "../view.js";
import { Stopwatch, caption, controls, digits, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { Solids } from "../solids.js";
import { ClothSkin } from "../cloth-skin.js";

const [COLUMNS, ROWS, SPACING, MASS] = [6, 21, 0.05, 0.01];
const FRAME = 1 / 60;
const GRAVITY = 9.81;
/** The strip should get longer by this part under its own weight. */
const WANTED = 0.12;
/** Link number i from below carries i particles, so the average link carries half of the strip. */
const COMPLIANCE = (WANTED * SPACING) / (MASS * GRAVITY * 0.5 * ROWS);
const FACTOR = 0.25;
const ROUNDS = [1, 2, 3, 4, 5, 6, 8, 10, 13, 16, 20, 24];
const LANES = [
  { kind: "factor", value: FACTOR, name: "Verlet", color: "s2", x: -0.3 },
  { kind: "compliance", value: COMPLIANCE, name: "XPBD", color: "s1", x: 0.3 },
];
const percent = (x) => `${digits(100 * x, 3)} %`;

/** The two triangles of each square between the threads. */
function squares() {
  const out = [];
  for (let row = 1; row < ROWS; row++) {
    for (let column = 1; column < COLUMNS; column++) {
      const d = row * COLUMNS + column;
      const [a, b, c] = [d - COLUMNS - 1, d - COLUMNS, d - 1];
      out.push(a, c, b, b, c, d);
    }
  }
  return new Uint32Array(out);
}

export function mount(root, { StripLab }) {
  const canvas = stage(root, "Two strips of cloth that hang next to each other, and the length that Hooke's law gives");
  const bar = controls(root);
  const rounds = bar.slider("Rounds in a step", { min: 1, max: 24, value: 3 }, () => mark());
  const steps = bar.slider("Steps in a picture", { min: 2, max: 10, value: 4 }, () => measure());
  const numbers = readouts(root, { factor: "Stretch with Verlet", compliance: "Stretch with XPBD", wanted: "Stretch after Hooke", time: "Computing time for a picture" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Stretch of the hanging strip", x: "Rounds in a step", y: "Stretch in percent" });
  const view = new View(canvas, { target: [0, -0.62, 0], fit: [0.75, 0.74], yaw: 0.35, pitch: 0.08 });
  const solids = new Solids(view);
  const watch = new Stopwatch();
  const make = ({ kind, value }) => {
    const lab = new StripLab(COLUMNS, ROWS, SPACING, MASS);
    lab.setSoftness(kind, value);
    return lab;
  };
  const labs = LANES.map(make);
  const skins = labs.map((lab) => new ClothSkin(squares(), lab.positions()));
  let series = [];

  /** Lets a strip come to rest for each number of rounds. */
  function measure() {
    series = LANES.map((lane) => ({
      name: lane.name,
      color: lane.color,
      points: ROUNDS.map((n) => {
        const lab = make(lane);
        lab.setKeep(0.9 ** (1 / steps.value));
        lab.step(FRAME / steps.value, 150 * steps.value, n);
        const stretch = lab.stretch();
        lab.free();
        return [n, 100 * stretch];
      }),
    }));
    mark();
  }

  function mark() {
    const wanted = { name: "Hooke's law", color: "muted", quiet: true, points: [ROUNDS[0], ROUNDS.at(-1)].map((n) => [n, 100 * WANTED]) };
    chart.update({ series: [...series, wanted], marker: rounds.value });
    say(rounds.value * steps.value < 12
      ? "With few rounds, the pull does not get from the lower end to the upper end in one step, so both strips are too long. Give them more rounds."
      : "The strip on the right has found its length and keeps it. The left one gets stiffer with every round, although nobody changed the fabric.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    solids.draw(LANES.map(({ x, color }, i) => ({ mesh: skins[i], place: [x, 0, 0], color: colors[color] })));
    const half = 0.5 * SPACING * (COLUMNS - 1);
    for (const { x } of LANES) view.capsule([x - half - 0.03, 0.01, 0], [x + half + 0.03, 0.01, 0], 0.012, colors.shape);
    const low = -SPACING * (ROWS - 1) * (1 + WANTED);
    view.line([-0.62, low, 0], [0.62, low, 0], colors.ink, 1.5, { dash: [6, 5], lift: 10 });
    view.text([0, low, 0], "Hooke", { align: "center", dx: 0, dy: 14 });
    view.flush();
  }

  measure();
  return {
    redraw() {
      mark();
      draw();
    },
    frame() {
      watch.run(() => {
        for (const lab of labs) {
          lab.setKeep(0.95 ** (1 / steps.value));
          lab.step(FRAME / steps.value, steps.value, rounds.value);
        }
      });
      labs.forEach((lab, i) => skins[i].move(lab.positions()));
      numbers.set({ factor: percent(labs[0].stretch()), compliance: percent(labs[1].stretch()), wanted: percent(WANTED), time: `${digits(watch.value, 2)} ms` });
      draw();
      view.dirty = false;
    },
  };
}
