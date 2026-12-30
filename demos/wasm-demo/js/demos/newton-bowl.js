// Newton's method and its relatives in a landscape, with the bowl that they use at each stop.

import { colors, draggable, fade } from "../view.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { Ground } from "../ground.js";
import { Relief, landOptions } from "../relief.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, player, readouts } from "../ui.js";

const METHODS = [["newton", "Newton", "s2"], ["safe", "Safe Newton", "s3"], ["bfgs", "BFGS", "s1"], ["steepest", "Only downhill", "muted"]];
const STARTS = { banana: [-1.2, 1.3], hills: [-0.4, 0.9], four: [1, 0.6] };
const MOST = 2000;
/** Jumps in the chart. */
const SHOWN = 40;
/** A slope that is so small counts as flat ground. */
const FLAT = 1e-6;
/** Levels of the bowl as parts of the way down to its flat place. */
const LEVELS = new Float64Array([-3, -1, 0, 0.5, 0.85]);
/** Rows of the bowl in 3D. */
const RINGS = 9;

export function mount(root, { NewtonWalk, landscapePicture, landscapeShades }) {
  const method = choice(root, "Method", METHODS.map(([id, name]) => [id, name]), "newton", () => pick());
  const view = new Ground(root, "A landscape, the way of the method, and the bowl that it uses at the current stop", { className: "tall" });
  const relief = new Relief(view, landscapePicture, { landscapeShades });
  const say = caption(root);
  const steps = player(root, { label: "Jump", interval: 0.8, onChange: () => (view.dirty = true) });
  const row = controls(root);
  const land = row.select("Landscape", landOptions("banana", "hills", "four"), "banana", () => load());
  const startX = row.slider("Start, left to right", { min: -5, max: 5, step: 0.05, value: 0, format: (v) => v.toFixed(2).replace("-", "−") }, () => change());
  const startY = row.slider("Start, down to up", { min: -5, max: 5, step: 0.05, value: 0, format: (v) => v.toFixed(2).replace("-", "−") }, () => change());
  const out = readouts(root, { jumps: "Jumps until the ground is flat", height: "Height there", kind: "It is" });
  const chart = lineChart(root, { title: "How steep it is after each jump", x: "Jumps", y: "Slope", log: true, height: 220 });

  let walks = new Map();
  let visits = [];

  function load() {
    relief.show(land.value);
    const [left, bottom, right, top] = relief.area;
    [startX.input.min, startX.input.max, startY.input.min, startY.input.max] = [left, right, bottom, top].map((v) => v.toFixed(1));
    [startX.value, startY.value] = STARTS[land.value];
    change();
  }

  function change() {
    for (const { walk } of walks.values()) walk.free();
    walks = new Map(METHODS.map(([id]) => {
      const walk = new NewtonWalk(land.value, id, startX.value, startY.value, MOST);
      const all = groups(walk.visits(), 8).map(([x, y, height, steep, dx, dy, part, opens]) => ({ x, y, height, steep, jump: [dx, dy], part, opens }));
      const flat = all.findIndex(({ steep }) => steep < FLAT);
      return [id, { walk, flat, visits: flat < 0 ? all : all.slice(0, flat + 1) }];
    }));
    chart.update({ series: METHODS.map(([id, name, color]) => ({ name, color, quiet: color === "muted", points: walks.get(id).visits.slice(0, SHOWN + 1).map(({ steep }, i) => [i, steep]).filter(([, steep]) => steep > 0) })) });
    pick();
  }

  function pick() {
    const { flat } = walks.get(method.value);
    visits = walks.get(method.value).visits;
    steps.setMax(visits.length - 1, 0);
    // The curvature at the end tells what kind of place it is. Only Newton can end on the wrong one.
    const end = visits.at(-1);
    out.set({
      jumps: flat < 0 ? `more than ${MOST}` : String(flat),
      height: digits(Math.abs(end.height) < 1e-9 ? 0 : end.height).replace("-", "−"),
      kind: flat < 0 ? "–" : method.value === "newton" && !end.opens ? "a pass or a peak" : "a valley",
    });
    view.dirty = true;
  }

  function sentence(now) {
    const { opens, part, jump } = visits[now];
    const last = now === visits.length - 1;
    if (last && method.value === "newton" && !opens) return "The ground is flat here, so Newton stops. But this is no valley: it goes down in some direction.";
    if (last) return now === 0 ? "The ground is flat here already." : "Arrived. The ground is flat, and it goes up in every direction.";
    const far = Math.hypot(...jump) * part;
    const text = `Jump ${now + 1} is ${digits(far, 3)} long.`;
    if (!opens) return `${text} The curvature here is that of a saddle or a hill. Its flat place is no lowest point, and Newton goes there anyway.`;
    if (method.value === "steepest") return `${text} It goes in the steepest direction, across the lines of equal height.`;
    if (method.value === "bfgs") return now === 0 ? `${text} BFGS knows no curvature yet, so its first bowl is round.` : `${text} The orange bowl is what BFGS has learned so far.`;
    if (part < 1) return `${text} The whole jump would not lead down far enough, so it takes only ${digits(part, 3)} of it.`;
    return `${text} The jump ends at the lowest place of the orange bowl.`;
  }

  function draw() {
    view.clear();
    relief.draw();
    const now = steps.step;
    const visit = visits[now];
    const at = ({ x, y }) => [x, y, 0];
    if (now < visits.length - 1 && method.value !== "steepest") {
      const { walk } = walks.get(method.value);
      if (view.solid) {
        const wide = Math.min(1.25 * Math.hypot(...visit.jump), 0.6 * Math.min(...view.fit));
        relief.sheet(walk.sheet(now, wide, RINGS, 41), RINGS, colors.s2, { lift: 5, alpha: 0.24 });
      } else strokePieces(view, groups(walk.bowlLines(now, relief.area, LEVELS, 160), 4), fade(colors.s2, 0.75), 1.6, { lift: 1 });
    }
    strokePath(view, visits.slice(now).map(at), fade(colors.ink, 0.22), 1.5, { lift: 2 });
    strokePath(view, visits.slice(0, now + 1).map(at), colors.ink, 2.5, { lift: 3 });
    visits.slice(0, now).forEach((v) => view.dot(at(v), 3.5, colors.ink, { lift: 4 }));
    if (now < visits.length - 1) {
      const { x, y, jump, part } = visit;
      if (part < 1) view.line([x, y, 0], [x + jump[0], y + jump[1], 0], colors.s2, 1.5, { dash: [4, 5], lift: 5 });
      view.arrow([x, y, 0], [part * jump[0], part * jump[1], 0], colors.s2, 3, 6);
    }
    if (now > 0) view.dot(at(visits[0]), 6, colors.ink, { lift: 7 });
    view.dot(at(visit), 8, colors.s2, { lift: 8 });
    view.flush();
    say(sentence(now));
  }

  draggable(view, () => [{
    at: [startX.value, startY.value, 0],
    move: (to) => {
      [startX.value, startY.value] = relief.inside(to);
      change();
    },
  }]);
  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
