// PCA as five moves of a cloud, next to the table that the points stand for.

import { colors, fade } from "../../demos/js/view.js";
import { caption, controls, h, player } from "../../demos/js/ui.js";
import { blend, plus, times } from "../linear/space.js";
import { cross, inner, measure, percent, switched, unit } from "./cloud.js";

/** Length, width and stem in cm. Invented. */
const LEAVES = {
  A: [4.6, 2.2, 1.2], B: [5.8, 3.6, 3.3], C: [6.9, 4.4, 1.4], D: [8.1, 3.4, 3.8],
  E: [8.8, 5.6, 2.1], F: [9.9, 6.2, 4.6], G: [11.2, 5.4, 2.6], H: [12.3, 7.1, 5.3],
};
const NAMES = Object.keys(LEAVES);
const COLUMNS = ["Length", "Width", "Stem"];
const NEW = ["1st", "2nd", "3rd"];
const THREE = ["s1", "s2", "s3"];
const UNITS = [["cm", "All in cm"], ["mm", "Width in mm"], ["same", "÷ standard deviation"]];
const [CENTER, FIRST, SECOND, TURN, DROP] = [1, 2, 3, 4, 5];

const ease = (t) => t * t * (3 - 2 * t);
const part = (t) => ease(Math.max(0, Math.min(1, t)));
const show = (x) => (Math.abs(x) >= 99.5 ? x.toFixed(0) : x.toFixed(1)).replace("-", "−").replace(/^−(0(\.0)?)$/, "$1");

/** Turns a vector around an axis with length 1. */
function turned(p, axis, angle) {
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  return plus(plus(times(p, c), cross(axis, p), s), axis, inner(axis, p) * (1 - c));
}

/** The turn that puts the components on the axes, done from 0 to 1. */
function toAxes(components) {
  if (components.length === 2) {
    const angle = Math.atan2(components[0][1], components[0][0]);
    return (p, t) => turned([...p, 0], [0, 0, 1], -angle * t).slice(0, 2);
  }
  const [a, b, c] = components;
  const angle = Math.acos(Math.max(-1, Math.min(1, (a[0] + b[1] + c[2] - 1) / 2)));
  const axis = unit([c[1] - b[2], a[2] - c[0], b[0] - a[1]]);
  return (p, t) => turned(p, axis, angle * t);
}

export function mount(root, lib) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const space = switched(left, "Eight leaves as points, with the directions that PCA finds", () => load(), { handles: () => (steps.step > SECOND || at !== steps.step ? [] : places().map((p, i) => ({ at: p, level: true, move: (to) => move(i, to) }))) });
  // From here, no leaf hides another one.
  [space.view.yaw, space.view.pitch] = [0.4, 0.34];
  const steps = player(left, { label: "Step", interval: 3.4, onChange: () => explain() });
  const say = caption(left);
  const row = controls(left);
  const unitOf = row.select("Units", UNITS, "cm", () => run());
  const table = h("table", { class: "leaf-table" });
  right.append(table);
  row.button("Reset", () => load());

  let leaves = [];
  /** The numbers as PCA gets them. */
  let rows = [];
  let cloud = null;
  let turn = null;
  /** Where the picture is, between two steps. */
  let at = 0;
  let dirty = true;

  const size = () => (space.flat ? 2 : 3);

  function load() {
    leaves = NAMES.map((name) => LEAVES[name].slice(0, size()));
    unitOf.options[1].textContent = `${COLUMNS[size() - 1]} in mm`;
    space.goal = null;
    run();
  }

  /** What each column is multiplied with. */
  function factors() {
    if (unitOf.value === "cm") return leaves[0].map(() => 1);
    if (unitOf.value === "mm") return leaves[0].map((_, i, all) => (i === all.length - 1 ? 10 : 1));
    const raw = measure(lib, leaves);
    const out = leaves[0].map((_, i) => 1 / Math.sqrt(raw.along(leaves[0].map((__, k) => Number(k === i))) || 1));
    raw.free();
    return out;
  }

  function run() {
    const scale = factors();
    rows = leaves.map((leaf) => leaf.map((v, i) => v * scale[i]));
    cloud?.free();
    cloud = measure(lib, rows);
    turn = toAxes(cloud.components);
    steps.setMax(DROP);
    explain();
  }

  /** Where a point is in the picture at this moment. */
  function place(p, moment = at) {
    const moved = turn(plus(p, cloud.mean, -part(moment)), part(moment - SECOND));
    if (moment > TURN) moved[moved.length - 1] *= 1 - part(moment - TURN);
    return moved;
  }
  const places = () => rows.map((p) => place(p));

  /** The table follows a point that somebody drags. The middle stays where it is until the next move. */
  function move(i, to) {
    const scale = rows[i].map((v, k) => v / leaves[i][k]);
    const back = at >= CENTER ? plus(to, cloud.mean) : to;
    leaves[i] = back.map((v, k) => Math.max(0.1, v / scale[k]));
    run();
  }

  function explain() {
    dirty = true;
    const { components, spreads, total } = cloud;
    const step = steps.step;
    const two = space.flat;
    const share = (k) => percent(spreads[k] / total);
    const recipe = (k) => components[k].map((v, i) => `${i ? (v < 0 ? " − " : " + ") : v < 0 ? "−" : ""}${Math.abs(v).toFixed(2)} × ${COLUMNS[i].toLowerCase()}`).join("");
    const lost = spreads.at(-1) / total;
    say([
      `Each row of the table is a point: the length to the right, the width ${two ? "up" : "to the back, and the stem up"}. Drag a point, and the table follows.`,
      "Subtract the mean of each column. The middle of the cloud is now at zero, and nothing else has changed.",
      `The first component is the direction with the widest shadows. It has ${share(0)} of the spread. Its recipe: ${recipe(0)}.`,
      `The second one is at a right angle, and has ${share(1)}.${two ? "" : ` The third one is at a right angle to both, and has only ${share(2)}.`}`,
      "Now turn everything, until the components are the axes. The table has new columns: how far each leaf is along each component. No distance has changed.",
      `Leave out the last column. ${two ? "One number per leaf" : "Two numbers per leaf"} instead of ${two ? "two" : "three"}, and ${percent(1 - lost)} of the spread is still there.${lost > 0.12 ? " But a large part is lost here." : ""}`,
    ][step]);
    fill(step);
  }

  function fill(step) {
    const { components, spreads } = cloud;
    const fresh = step >= TURN;
    const cells = rows.map((p) => {
      const x = step >= CENTER ? plus(p, cloud.mean, -1) : p;
      return fresh ? components.map((c) => inner(c, x)) : x;
    });
    const unitName = (i, all) => ({ cm: "cm", mm: i === all.length - 1 ? "mm" : "cm", same: "÷ dev." })[unitOf.value];
    const gone = (i, all) => (step === DROP && i === all.length - 1 ? "gone" : null);
    const foot = step < CENTER ? cloud.mean : fresh ? spreads : components[0].map((_, i) => cloud.along(components[0].map((__, k) => Number(k === i))));
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, "Leaf"), ...components.map((_, i, all) => h("th", { class: gone(i, all) }, ...(fresh ? [NEW[i]] : [COLUMNS[i], h("br"), unitName(i, all)]))))),
      h("tbody", {}, ...cells.map((line, k) => h("tr", {}, h("th", { scope: "row" }, NAMES[k]), ...line.map((v, i, all) => h("td", { class: gone(i, all) }, show(v)))))),
      h("tfoot", {}, h("tr", {}, h("th", { scope: "row" }, step < CENTER ? "Mean" : "Spread"), ...foot.map((v, i, all) => h("td", { class: gone(i, all) }, show(v))))),
    );
  }

  /** A grid on the floor that reaches a bit further than the points, and an axis for each column. */
  function floor(points, names) {
    const ends = [0, 1, 2].map((k) => [Math.min(0, ...points.map((p) => p[k])), Math.max(0, ...points.map((p) => p[k]))]);
    const step = space.spacing(20);
    const [[x0, x1], [y0, y1], [, z1]] = ends.map(([lo, hi]) => [lo - (lo < 0 ? step : 0), hi + step]);
    for (let x = Math.ceil(x0 / step) * step; x <= x1; x += step) space.line([x, y0, 0], [x, y1, 0], colors.line, 1, { lift: -1e4 });
    for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) space.line([x0, y, 0], [x1, y, 0], colors.line, 1, { lift: -1e4 });
    [[x1, 0, 0], [0, y1, 0], [0, 0, z1]].forEach((tip, k) => {
      if (k === 2 && at > TURN + 0.5) return;
      space.arrow([0, 0, 0], tip, colors.muted, { width: 1.6, lift: -1e3 });
      const [p, q] = [space.pixel([0, 0, 0]), space.pixel(tip)];
      const long = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      space.label([q[0] + (20 * (q[0] - p[0])) / long, q[1] + (16 * (q[1] - p[1])) / long], names[k], colors["ink-2"], true);
    });
  }

  function draw() {
    const { components, spreads, mean } = cloud;
    const two = space.flat;
    const now = places();
    const next = rows.map((p) => place(p, steps.step));
    // The room around a cloud in space is mostly empty, so its corners may leave the picture.
    const all = [...next, times(mean, 0)];
    space.aim(two ? all : all.map((p) => blend(p, next[3], 0.22)), { least: 0.4 * Math.sqrt(spreads[0]) });
    space.start();
    const names = at > TURN - 0.5 ? NEW : COLUMNS;
    if (two) space.ground({ names });
    else floor(now, names);

    const middle = place(mean);
    const tip = (axis, long) => place(plus(mean, axis, long));
    const seen = [part(at - CENTER), part(at - FIRST), part(at - FIRST)];
    if (!two && seen[1] > 0) {
      const [a, b] = [0, 1].map((k) => 1.12 * Math.max(...rows.map((p) => Math.abs(inner(components[k], plus(p, mean, -1))))));
      const corner = (s, t) => place(plus(plus(mean, components[0], s * a), components[1], t * b));
      space.polygon([corner(1, 1), corner(-1, 1), corner(-1, -1), corner(1, -1)], { fill: fade(colors.s1, 0.1 * seen[1]), stroke: fade(colors.s1, 0.5 * seen[1]), width: 1.5, lift: -50 });
    }
    components.forEach((axis, k) => {
      if (!seen[k]) return;
      const long = 1.1 * Math.sqrt(spreads[k]) * seen[k];
      const last = k === components.length - 1 && at > TURN;
      if (last && at >= DROP) return;
      if (!k) space.line(tip(axis, -2.4 * long), tip(axis, 2.4 * long), fade(colors.s1, 0.45), 2, { lift: -40 });
      const end = tip(axis, long);
      const [p, q] = [space.pixel(middle), space.pixel(end)];
      const readable = Math.hypot(q[0] - p[0], q[1] - p[1]) > 18 && at <= TURN - 0.5;
      space.arrow(middle, end, colors[THREE[k]], { width: 4, name: readable ? NEW[k] : undefined, lift: 300 });
    });

    now.forEach((p, i) => {
      // The way to the line or the plane on which the shadow lies.
      if (at >= FIRST && at <= TURN + 0.999) {
        const x = plus(rows[i], mean, -1);
        const kept = components.slice(0, at > FIRST + 0.5 && !two ? 2 : 1).reduce((sum, axis) => plus(sum, axis, inner(axis, x)), mean);
        space.line(p, place(kept), fade(colors.ink, 0.35), 1.4, { lift: -20 });
      } else if (!two && at < FIRST) space.line(p, [p[0], p[1], 0], fade(colors.muted, 0.6), 1.2, { lift: -20 });
      letter(p, NAMES[i]);
    });
    space.finish();
  }

  function letter(p, name) {
    const [x, y] = space.pixel(p);
    const { view } = space;
    const depth = view.project(p.length > 2 ? [p[0], p[2], -p[1]] : [...p, 0])[2];
    view.push(500 + depth, (c) => {
      c.beginPath();
      c.arc(x, y, 9.5, 0, 7);
      c.fillStyle = colors.ink;
      c.strokeStyle = colors.stage;
      c.lineWidth = 3;
      c.stroke();
      c.fill();
      c.font = "600 11.5px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillStyle = colors.stage;
      c.fillText(name, x, y + 4);
    });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      const way = steps.step - at;
      // One step takes a second, and a jump over several ones is faster.
      if (way) {
        const before = part(at - TURN);
        at = Math.abs(way) < 1e-6 ? steps.step : at + Math.sign(way) * Math.min(Math.abs(way), dt * Math.max(1, Math.abs(way)));
        // The flat picture at the end is easier to read from above.
        if (!space.flat) space.view.pitch += 0.45 * (part(at - TURN) - before);
        dirty = true;
      }
      const moved = space.tick(dt);
      if (dirty || moved) draw();
      dirty = false;
    },
  };
}
