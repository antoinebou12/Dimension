// Planning with a rule: an arm with three joints carries a glass, or slides along a rail.

import { View, colors, draggable, fade, mix } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, readouts } from "../ui.js";
import { drawArm, drawFoot, drawObstacles, flatten } from "../arm-map.js";

const RULES = [["free", "No rule"], ["upright", "Keep the glass upright"], ["rail", "Keep the hand on the rail"]];
const RAIL = 0.45;
/** The arm stands on a table, which is in its way like everything else. */
const TABLE = { at: [0, -0.31], half: [2.5, 0.19] };
/** Obstacles, and the hand at the start and at the goal. */
const SCENES = {
  glass: { obstacles: [{ at: [1.2, 0.9], half: [0.45, 0.05] }], ends: [[1.35, 0.35], [1.15, 1.2]] },
  rail: { obstacles: [{ at: [1, 0.8], radius: 0.12 }], ends: [[1.65, RAIL], [0.3, RAIL]] },
};
/** Half of the thickness of the bones in the picture. The planner takes twice as much. */
const BONE = 0.05;
/** The glass is flat like the arm: half of its width, its height, and how high the water stands. */
const GLASS = { half: 0.05, height: 0.14, full: 0.8 };
const STEP = 0.12;
const SAMPLES = 160;
/** After this many rounds, there is most likely no way. */
const MOST = 6000;
const SHORTCUTS = 150;
const SECONDS = 6;

export function mount(root, { GlassArm, waterLeft }) {
  const rule = choice(root, "Rule", RULES, "upright", () => search(true));
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const canvas = (label, className) => {
    const el = h("canvas", { class: `stage square ${className}`, role: "img", "aria-label": label });
    pair.append(el);
    return el;
  };
  const room = new View(canvas("The arm carries a glass around an obstacle", ""), { flat: true, target: [0.5, 0.85, 0], fit: [1.45, 1.3] });
  const cube = new View(canvas("The space of the three angles, with the surface of the rule, both trees and the path", "grab"), { fit: [4.3, 4.3], yaw: 0.75, pitch: 0.42 });
  const say = caption(root);
  const bar = controls(root);
  const pull = bar.slider("Random poses, moved onto the rule", { min: 0, max: 100, value: 100, format: (v) => `${v}%` });
  const trees = bar.toggle("Show the trees", true);
  bar.button("Other random numbers", () => {
    seed++;
    search(true);
  });
  const numbers = readouts(root, { now: "Error now", worst: "Largest error on the way", water: "Water left in the glass", poses: "Poses in both trees" });
  root.append(h("p", { class: "note" }, "For the planner, the bones are twice as thick as in the picture, so the glass has room as well. The table is an obstacle, too."));
  const chart = lineChart(root, { title: "Error along the path", x: "Part of the way in %", y: "Error in ° or mm", height: 200 });

  let seed = 3;
  let arms = {};
  let searches = {};
  /** Searches that are not done yet, for this rule and for the other one in the chart. */
  let jobs = [];
  /** Whether the start or the goal touches something. */
  let stuck = false;
  let scene = SCENES.glass;
  let cloud = [];
  let branches = [];
  let errors = {};
  let water = [];
  let run = 0;

  const onRail = () => rule.value === "rail";
  /** Degrees of the glass, or millimeters from the rail. */
  const errorOf = (pose) => {
    if (!onRail()) return (Math.abs(arms.free.tilt(pose)) * 180) / Math.PI;
    return 1000 * Math.abs(arms.free.joints(pose)[5] - RAIL);
  };
  const unit = (v) => (onRail() ? `${digits(v, 2)} mm` : `${digits(v, 2)}°`);

  /** Starts again. The work itself happens in `work`, a few milliseconds per frame. */
  function search(fresh) {
    for (const thing of [...Object.values(arms), ...Object.values(searches), ...jobs.map(({ one }) => one)]) thing.free();
    scene = onRail() ? SCENES.rail : SCENES.glass;
    // Without a rule, there is nothing to move onto.
    pull.input.disabled = rule.value === "free";
    const strict = onRail() ? "rail" : "upright";
    const flat = flatten([...scene.obstacles, TABLE]);
    arms = { free: new GlassArm(flat, "free", 0), [strict]: new GlassArm(flat, strict, RAIL) };
    [searches, errors, jobs, branches, water] = [{}, {}, [], [], []];
    // Both start and end in the same poses, with an upright glass.
    const ends = scene.ends.map(([x, y]) => arms.free.reach(x, y, true));
    stuck = false;
    // The one in the picture comes first.
    for (const name of [rule.value, ...Object.keys(arms).filter((name) => name !== rule.value)]) {
      try {
        jobs.push({ name, one: arms[name].search(...ends, STEP, seed), rounds: 0, tries: 0, found: false });
      } catch {
        stuck = true;
      }
    }
    cloud = rule.value === "free" ? [] : groups(arms[rule.value].cloud(1500, 5), 7);
    if (!jobs.length) finish();
    if (fresh) run = 0;
  }

  /** Goes on with the searches for some milliseconds. */
  function work(milliseconds) {
    const end = performance.now() + milliseconds;
    while (jobs.length && performance.now() < end) {
      const [job] = jobs;
      if (!job.found) {
        job.found = job.one.grow(10);
        job.rounds += 10;
        if (!job.found && job.rounds >= MOST) {
          jobs.shift().one.free();
          finish();
        }
      } else if (job.tries < SHORTCUTS) {
        job.one.shorten(5);
        job.tries += 5;
      } else {
        searches[job.name] = job.one;
        errors[job.name] = Array.from({ length: SAMPLES + 1 }, (_, i) => errorOf(job.one.along(i / SAMPLES)));
        jobs.shift();
        finish();
      }
    }
    const seen = jobs[0]?.name === rule.value ? jobs[0].one : null;
    if (seen) branches = groups(seen.branches(), 7);
  }

  /** What follows from the end of a search: the trees, the water and the chart. */
  function finish() {
    const own = rule.value;
    if (searches[own]) branches = groups(searches[own].branches(), 7);
    // Water that has run out does not come back.
    let left = 1;
    water = (errors[own] ?? []).map((angle) => {
      if (!onRail()) left = Math.min(left, waterLeft((angle * Math.PI) / 180, GLASS.full, GLASS.height / (2 * GLASS.half)));
      return left;
    });
    chart.update({ series: Object.entries(errors).map(([name, values]) => ({
      name: { free: "no rule", upright: "upright", rail: "on the rail" }[name], color: name === "free" ? "s2" : "s1",
      points: values.map((v, i) => [(100 * i) / SAMPLES, v]),
    })) });
  }

  /** From 0 to 1, with a rest at both ends. */
  const part = () => Math.min(1, Math.max(0, 1.25 * run - 0.1));

  function drawGlass(joints, tilt, left) {
    const [x, y] = [joints[4], joints[5]];
    const [s, c] = [Math.sin(tilt), Math.cos(tilt)];
    const at = (a, b) => [x + a * c - b * s, y + a * s + b * c, 0];
    const { half, height, full } = GLASS;
    const low = -0.05;
    const outline = [at(-half, low + height), at(-half, low), at(half, low), at(half, low + height)];
    // The water stays level in the room, so it is the part of the glass below a level line.
    const corners = [[-half, 0], [half, 0], [half, height], [-half, height]].map(([a, b]) => [a * c - b * s, a * s + b * c]);
    const wanted = left * full * 2 * half * height;
    let [lowest, highest] = [Math.min(...corners.map((p) => p[1])), Math.max(...corners.map((p) => p[1]))];
    const [base] = [at(0, low)];
    let filled = [];
    for (let i = 0; i < 24; i++) {
      const level = (lowest + highest) / 2;
      filled = below(corners, level);
      if (area(filled) < wanted) lowest = level;
      else highest = level;
    }
    const pixels = (points) => points.map(([a, b]) => room.project([base[0] + a, base[1] + b, 0]));
    if (left > 0.01) room.push(20, (g) => {
      g.beginPath();
      pixels(filled).forEach(([a, b], i) => (i ? g.lineTo(a, b) : g.moveTo(a, b)));
      g.closePath();
      g.fillStyle = colors.s1;
      g.fill();
    });
    strokePath(room, outline, colors.ink, 2.5, { lift: 21 });
  }

  function draw() {
    const own = rule.value;
    const path = searches[own];
    const [pose, now] = path ? [path.along(part()), Math.round(part() * SAMPLES)] : [null, 0];
    room.clear();
    drawObstacles(room, scene.obstacles, { letters: false });
    room.polygon([[-3, -0.12, 0], [3, -0.12, 0], [3, -3, 0], [-3, -3, 0]], { fill: mix(colors.stage, colors.shape, 0.5), lift: -20 });
    drawFoot(room, BONE);
    if (onRail()) room.line([-3, RAIL, 0], [3, RAIL, 0], colors.s2, 4, { lift: -15 });
    scene.ends.forEach(([x, y], i) => {
      const joints = arms.free.joints(arms.free.reach(x, y, true));
      drawArm(room, joints, BONE, colors.shape, { alpha: 0.4, lift: -8 });
      room.text([x, y, 0], ["start", "goal"][i], { dx: 0, dy: 26, align: "center", color: colors.muted });
    });
    if (path) {
      strokePath(room, Array.from({ length: 81 }, (_, i) => {
        const joints = arms.free.joints(path.along(i / 80));
        return [joints[4], joints[5]];
      }), mix(colors.stage, colors.ink, 0.45), 2, { lift: -2, dash: [5, 5] });
      const joints = arms.free.joints(pose);
      drawArm(room, joints, BONE, colors.ink, { alpha: 0.8, lift: 2 });
      if (onRail()) room.dot([joints[4], joints[5], 0], 8, colors.s2, { lift: 20 });
      else drawGlass(joints, arms.free.tilt(pose), water[now]);
    }
    room.flush();

    cube.clear();
    const middle = [Math.PI / 2, 0, 0];
    // The third angle goes up, and the first one to the right.
    const at = ([a, b, c]) => [a - middle[0], c, -b];
    const limits = groups(arms.free.limits(), 2);
    cube.wireBox([limits[0][0] - middle[0], limits[2][0], limits[1][0]], [limits[0][1] - middle[0], limits[2][1], limits[1][1]], colors.line, 1.5, { lift: -1e3 });
    const t = pull.value / 100;
    for (const n of cloud) {
      const p = at([0, 1, 2].map((k) => n[k] + t * (n[3 + k] - n[k])));
      const [x, y, z, k] = cube.project(p);
      const color = t === 1 && !n[6] ? fade(colors.s2, 0.55) : fade(colors.muted, 0.5);
      cube.push(z, (c) => {
        c.fillStyle = color;
        c.fillRect(x - 0.022 * k, y - 0.022 * k, 0.044 * k, 0.044 * k);
      });
    }
    if (trees.checked) for (const [tree, a, b, c, d, e, f] of branches) cube.line(at([a, b, c]), at([d, e, f]), tree ? colors["seq-1"] : colors.s1, 1.6, { lift: 0.5 });
    if (path) {
      cube.path(Array.from({ length: 81 }, (_, i) => at(path.along(i / 80))), colors.ink, 3, { lift: 2 });
      cube.dot(at(pose), 7, colors.ink, { lift: 10 });
    }
    scene.ends.forEach(([x, y], i) => {
      const p = at(arms.free.reach(x, y, true));
      cube.dot(p, 6, i ? colors["seq-1"] : colors.s1, { lift: 9 });
      cube.text(p, ["start", "goal"][i]);
    });
    [[limits[0][1] - middle[0], limits[2][0], 0, "elbow"], [0, limits[2][0], limits[1][1], "shoulder"], [limits[0][0] - middle[0], 0, limits[1][1], "wrist"]].forEach(([x, y, z, name]) => cube.text([x, y, z], name, { color: colors.muted }));
    cube.flush();

    if (!path) {
      const busy = jobs[0]?.name === own;
      if (stuck) say("The arm touches the obstacle at the start or at the goal. Move the obstacle.");
      else say(busy ? "Two trees grow through the space of the three angles." : "There is no path, or the trees have not found it. Move the obstacle, or try other random numbers.");
      numbers.set({ now: "–", worst: "–", water: "–", poses: busy ? branches.length + 2 : "–" });
      return;
    }
    const worst = Math.max(...errors[own]);
    numbers.set({
      now: unit(errors[own][now] < 1e-3 ? 0 : errors[own][now]), worst: worst < 1e-3 ? "below 0.001" : unit(worst),
      water: onRail() ? "no glass" : `${Math.round(100 * water[now])}%`, poses: branches.length + 2,
    });
    if (own === "free") say("Without a rule, the path is straight in the space of angles wherever it can be. Nobody told the planner about the water.");
    else if (own === "upright") say("All allowed poses lie on a tilted plane: shoulder, elbow and wrist angle add up to 0. Dots in orange touch the obstacle.");
    else say("All allowed poses lie on a curved surface. Each new pose is first a straight step, and then Newton's method moves it back onto the surface.");
  }

  // Drag the pictures to look from another side. The obstacle can be moved, too.
  draggable(room, () => scene.obstacles.map((obstacle) => ({
    at: [...obstacle.at, 0],
    move: ([x, y]) => {
      obstacle.at = [Math.max(-1.2, Math.min(1.6, x)), Math.max(0.1, Math.min(1.9, y))];
      search(false);
    },
  })));
  search(true);
  return {
    redraw: draw,
    frame(dt) {
      if (jobs.length) work(4);
      if (searches[rule.value]) run = (run + dt / SECONDS) % 1;
      draw();
    },
  };
}

/** The part of a polygon below a height. */
function below(points, level) {
  const out = [];
  points.forEach((p, i) => {
    const q = points[(i + 1) % points.length];
    if (p[1] <= level) out.push(p);
    if (p[1] <= level !== q[1] <= level) {
      const t = (level - p[1]) / (q[1] - p[1]);
      out.push([p[0] + t * (q[0] - p[0]), level]);
    }
  });
  return out;
}

const area = (points) => Math.abs(points.reduce((sum, [x, y], i) => {
  const [u, v] = points[(i + 1) % points.length];
  return sum + x * v - u * y;
}, 0)) / 2;
