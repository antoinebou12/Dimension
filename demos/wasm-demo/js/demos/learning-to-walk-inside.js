// The way back through one run: the tape of one piece at a time, and what each moment could change.

import { lineChart } from "../chart.js";
import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { drawCreature, drawGround, long, triples } from "./learning-to-walk.js";

const FACES = [[0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5], [4, 5, 7, 6], [0, 2, 3, 1]];
const BUDGET = 6;
const bytes = (v) => (v < 1e6 ? `${digits(v / 1e3, 2)} kB` : `${digits(v / 1e6, 2)} MB`);

export function mount(root, { WalkerTrip, WalkerSchool, walkerTick }) {
  const who = choice(root, "Whose run", [["learned", "After 100 lessons"], ["new", "A new creature"]], "learned", () => load(true));
  const row = h("div", { class: "main-side" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const canvas = stage(left, "The creature at the moment that the way back has reached, with an arrow at each point.", "photo-low");
  legend(left, [["s1", "The creature at this moment"], ["s2", "The push at each point that would help most"]]);
  const lane = stage(left, "The run from left to right, cut into pieces. The way back goes from right to left.", "strip");
  const steps = player(left, { label: "Pieces", onChange: () => (waiting = true), interval: 0.35 });
  const chart = lineChart(right, { title: "What 1 m/s more at a moment is worth", x: "Seconds", y: "Meters", log: true, height: 260 });
  const say = caption(root);
  const bar = controls(root);
  const time = bar.slider("Time of the run", { min: 1, max: 10, value: 2, format: (v) => `${v} s` }, () => load(false));
  const piece = bar.slider("Steps in one piece", { min: 1, max: 100, value: 20 }, () => load(false));
  const numbers = readouts(root, { tape: "Longest tape", kept: "States kept", whole: "One tape for all steps", slope: "Length of the whole slope" });
  const view = new View(canvas, { target: [0, 0.5, 0], fit: [1.5, 0.85], yaw: -0.4, pitch: 0.25 });
  const strip = new View(lane, { flat: true, orbit: false });
  const tick = walkerTick();
  const school = new WalkerSchool("legs", 1, 0);
  const [springs, lengths] = [triples(school.springs()), school.restLengths()];
  school.free();
  let trip = null;
  /** What was found at each piece, so that the reader can go in both directions. */
  let moments = [];
  let pieces = 0;
  /** Whether the numbers below the picture belong to another step. */
  let waiting = false;

  const count = () => Math.round(time.value / tick);

  function load(fresh) {
    trip?.free();
    trip = new WalkerTrip(who.value === "learned", count(), piece.value);
    pieces = trip.left;
    moments = [trip.moment()];
    if (fresh) steps.restart();
    steps.setMax(pieces, pieces);
  }

  /** Goes back as far as the step needs, but only for a few milliseconds in each frame. */
  function work() {
    const start = performance.now();
    while (moments.length <= steps.step && performance.now() - start < BUDGET && trip.back()) moments.push(trip.moment());
    if (moments.length <= steps.step) return;
    waiting = false;
    show();
  }

  function show() {
    const echo = trip.echo();
    const first = Math.max(0, pieces - steps.step) * piece.value;
    const every = Math.ceil(echo.length / 400);
    const points = [];
    for (let i = first; i < echo.length; i += every) points.push([i * tick, echo[i]]);
    chart.update({ series: [{ name: "Worth", color: "s1", points }] });
    const [tape, kept] = trip.memory();
    const done = steps.step === pieces;
    const size = Math.hypot(...trip.slope());
    numbers.set({
      tape: steps.step ? bytes(tape) : "–",
      kept: bytes(kept),
      whole: steps.step ? bytes((tape * count()) / Math.min(piece.value, count())) : "–",
      slope: done ? `${long(size)} m` : "–",
    });
    const strongest = echo.reduce((a, b) => Math.max(a, b), 0);
    say(!steps.step ? `The first run is over. It has kept ${pieces} states and no tape. At the end, no push can change the distance any more, so all arrows have the length 0.`
      : !done ? `The way back has reached ${(first * tick).toFixed(2)} s. It took the state from there, repeated ${piece.value} steps on a tape and went backwards through them. The arrows are the result for this moment.`
        : `The start is reached. ${strongest > 50 ? `A push of 1 m/s early in the run would be worth ${long(strongest)} m if the slope stayed the same all the way. It does not. The slope is exact, but only for tiny changes.` : "The slopes of all pieces together tell how to change each of the 60 numbers of the gait."}`);
    view.dirty = true;
  }

  function draw() {
    const moment = moments[Math.min(steps.step, moments.length - 1)];
    const half = moment.length / 2;
    const [places, slopes] = [moment.subarray(0, half), triples(moment.subarray(half))];
    const middle = triples(places).reduce((sum, [x]) => sum + x, 0) / (half / 3);
    view.target = [middle, 0.5, 0];
    view.clear();
    drawGround(view, middle, { width: 0.8, reach: 2.5, label: 1 });
    drawCreature(view, { places, springs, lengths, faces: FACES, color: colors.s1 });
    const most = Math.max(...slopes.map((s) => Math.hypot(...s)));
    if (most > 0) triples(places).forEach((p, i) => view.arrow(p, slopes[i].map((v) => (0.5 * v) / most), colors.s2, 2.5, 10));
    view.flush();

    strip.clear();
    const c = strip.context;
    const width = strip.width / pieces;
    for (let i = 0; i < pieces; i++) {
      const behind = pieces - 1 - i;
      const now = behind === steps.step - 1;
      c.fillStyle = now ? colors.s2 : behind < steps.step ? colors.s1 : fade(colors.muted, 0.35);
      const gap = width > 6 ? 2 : 0;
      c.fillRect(i * width, 0, Math.max(0.5, width - gap), strip.height);
    }
  }

  load(true);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (waiting) work();
      if (view.dirty || strip.dirty) draw();
      view.dirty = strip.dirty = false;
    },
  };
}
