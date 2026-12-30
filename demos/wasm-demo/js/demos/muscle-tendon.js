// A biceps and a triceps in space, as soft bodies on elastic tendons, and what the program knows about them.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { add, cross, dot, normalize, scale, sub, vectors } from "../math.js";
import { Plot } from "../plot.js";
import { Skin, Solids } from "../solids.js";
import { Skeleton, Tube, even, flesh, tendon } from "../muscle-arm.js";
import { iconButton } from "../icons.js";

const [BICEPS, TRICEPS] = [0, 1];
const NAMES = ["Biceps", "Triceps"];
const COLORS = ["s1", "s2"];
/** Radius of the round end of the upper arm bone, and the points in each slice of a belly. */
const PULLEY = 0.018;
const [SLICE, INSIDE] = [17, 9];
const RADIUS = 0.0045;
const MOST = 143;
/** A blow against the hand in newtons, and how long it takes. */
const [BLOW, BLOW_TIME] = [-120, 0.06];
/** Angles for the exercise in degrees, and seconds for each. */
const [EXERCISE, PAUSE] = [[125, 25], 2.4];
/** Seconds of the past that the third plot shows. */
const PAST = 3;
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;

export function mount(root, { MuscleElbow, muscleCurves }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "An arm with bones, a biceps and a triceps. Drag to look from another side.", "tall"), { target: [0.1, -0.32, 0], fit: [0.33, 0.42], yaw: -0.35, pitch: 0.1 });
  const say = caption(left);
  const who = choice(right, "Who decides", [["hold", "Hold an angle"], ["signals", "You are the nerve"]], "hold", () => change());
  const bar = controls(right);
  const weight = bar.slider("Weight in the hand", { min: 0, max: 15, value: 4, format: (v) => `${v} kg` }, () => set());
  const angle = bar.slider("Bend the elbow", { min: 0, max: MOST, value: 90, format: degrees }, () => stop());
  const tension = bar.slider("Both muscles pull", { min: 0, max: 60, step: 5, value: 0, format: (v) => `${v} %` }, () => set());
  const signals = NAMES.map((name, i) => bar.slider(`Signal to the ${name.toLowerCase()}`, { min: 0, max: 100, value: i ? 0 : 20, format: (v) => `${v} %` }, () => set()));
  const shoulder = bar.slider("Lift the upper arm", { min: 0, max: 165, step: 5, value: 0, format: degrees }, () => set());
  const lines = bar.toggle("Show the fibers", true);
  iconButton(bar, "hit", "Hit the hand", () => (blow = BLOW_TIME));
  iconButton(bar, "exercise", "Exercise", () => {
    who.value = "hold";
    change();
    playing = true;
    clock = 0;
  });
  const numbers = readouts(right, { angle: "Elbow", biceps: "Pull of the biceps", triceps: "Pull of the triceps", thick: "Thickness of the biceps", volume: "Volume of both", tendon: "Its tendon is longer by" });

  // The same moment, as the program sees it.
  const grid = h("div", { class: "pair" });
  root.append(grid);
  legend(root, [["s1", "Biceps"], ["s2", "Triceps"], ["s3", "Weight and forearm"]]);
  const panel = (title, label) => {
    const place = h("div", {}, h("h3", {}, title));
    grid.append(place);
    return new View(stage(place, label, "low"), { flat: true, fit: [0.36, 0.26] });
  };
  const levers = panel("Strings and levers", "The elbow from the side: both muscles as strings, the lever of each one, and the forces.");
  const torques = panel("Torques at the elbow", "The torque of the biceps, of the triceps and of the weight. They cancel when the arm holds still.");
  const arms = panel("Moment arms", "The moment arm of both muscles for each angle of the elbow");
  const past = panel("Signal and activation", "The signals of the nerves and the activation of both muscles in the last three seconds");
  const byLength = panel("Force for each length", "The force of a muscle for each length of its fibers, with both muscles as points");
  const bySpeed = panel("Force for each speed", "The force of a muscle for each speed of its fibers, with both muscles as points");

  const arm = new MuscleElbow();
  const solids = new Solids(view);
  const skeleton = new Skeleton();
  const triangles = arm.surface();
  const fibers = arm.fibers();
  const last = fibers.length / SLICE - 1;
  // The skin at both ends, where the tendons start, gets their color.
  const slice = (i) => Math.floor(triangles[3 * i] / SLICE);
  const ends = Array.from({ length: triangles.length / 3 }, (_, i) => slice(i) < 2 || slice(i) >= last - 2);
  const skins = [BICEPS, TRICEPS].map((m) => new Skin(triangles, ends, arm.points(m)));
  const cords = [BICEPS, TRICEPS].map((m) => tendons(m, arm.points(m)).map((rings) => new Tube(rings, 12)));
  const curve = [BICEPS, TRICEPS].map((m) => arm.momentArms(m, 60));
  const curveLength = Array.from({ length: 61 }, (_, i) => 0.4 + i / 50).map((x) => [x, ...muscleCurves(x, 0)]);
  const curveSpeed = Array.from({ length: 81 }, (_, i) => -1 + i / 40).map((x) => [x, muscleCurves(1, x)[1]]);
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let [clock, time, blow, failing] = [0, 0, 0, 0];
  /** Time, and for each muscle its signal and its activation. */
  let history = [];

  function set() {
    const by = who.value === "signals";
    arm.set(weight.value, radians(shoulder.value));
    if (by) arm.excite(signals[0].value / 100, signals[1].value / 100);
    else arm.hold(radians(angle.value), tension.value / 100);
  }
  /** Shows the controls that belong to the choice. */
  function change() {
    const by = who.value === "signals";
    if (by) playing = false;
    for (const slider of [angle, tension]) slider.input.parentElement.hidden = by;
    for (const slider of signals) slider.input.parentElement.hidden = !by;
    set();
  }
  function stop() {
    playing = false;
    set();
  }

  /** Rings for the upper and the lower tendon, outside of the belly. */
  function tendons(m, points) {
    const at = (i) => [points[3 * i], points[3 * i + 1], points[3 * i + 2]];
    const line = vectors(arm.cord(m));
    const [top, end] = [at(0), at(last * SLICE)];
    const thick = Math.hypot(...sub(at(SLICE - 1), top));
    // The belly ends on a straight piece of the line. Go on from there.
    let [best, from] = [Infinity, 1];
    for (let i = 1; i < line.length; i++) {
      const [a, way] = [line[i - 1], sub(line[i], line[i - 1])];
      const part = Math.min(1, Math.max(0, dot(sub(end, a), way) / dot(way, way)));
      const off = Math.hypot(...sub(end, add(a, scale(way, part))));
      if (off < best - 1e-6) [best, from] = [off, i];
    }
    const ring = (at, i) => ({ at, radius: Math.max(RADIUS, thick * (1 - 0.12 * i)) });
    return [even([top, line[0]], 6).points.map(ring), even([end, ...line.slice(from)], 24).points.map(ring)];
  }

  function draw3d(state) {
    const [elbow, hand] = vectors(arm.joints());
    const low = hand[1] - 2 * Skeleton.size(weight.value);
    view.target = [0, 1, 2].map((k) => (Math.min(0, elbow[k], k === 1 ? low : hand[k]) + Math.max(0, elbow[k], hand[k])) / 2);
    view.clear();
    const items = skeleton.parts(elbow, hand, { load: weight.value, iron: colors.s3 });
    const eye = view.fromView([0, 0, 1]);
    for (const m of [BICEPS, TRICEPS]) {
      const points = arm.points(m);
      const active = state[m][1];
      skins[m].move(points);
      items.push({ mesh: skins[m], color: flesh(active), core: tendon() });
      tendons(m, points).forEach((rings, i) => {
        cords[m][i].move(rings);
        items.push({ mesh: cords[m][i], color: tendon() });
      });
      const at = (i) => [points[3 * i], points[3 * i + 1], points[3 * i + 2]];
      if (lines.checked) drawFibers(at, eye, active);
      view.text(at(7 * SLICE), NAMES[m], { dx: m ? -46 : 46, dy: 4, align: m ? "right" : "left", color: colors[COLORS[m]] });
    }
    solids.draw(items);
    if (blow > 0) {
      const way = normalize(cross(sub(hand, elbow), [0, 0, 1]));
      view.arrow(add(hand, scale(way, -0.2)), scale(way, 0.16), colors.s2, 4, 1e3);
    }
    view.flush();
  }

  /** A point between two others on a round slice around a middle. */
  function between(a, b, middle, part) {
    const [u, v] = [sub(a, middle), sub(b, middle)];
    const mean = add(scale(u, 1 - part), scale(v, part));
    const far = (1 - part) * Math.hypot(...u) + part * Math.hypot(...v);
    return add(middle, scale(normalize(mean), 1.01 * far));
  }

  /** The fibers on the side of the belly that you see. */
  function drawFibers(at, eye, active) {
    const color = mix(flesh(Math.max(0.35, active)), "#000000", 0.35);
    for (let k = INSIDE; k < SLICE; k++) {
      const line = Array.from(fibers.subarray(k * (last + 1), (k + 1) * (last + 1)), at);
      const next = Array.from(fibers.subarray(((k - INSIDE + 1) % (SLICE - INSIDE) + INSIDE) * (last + 1)).subarray(0, last + 1), at);
      for (let i = 2; i < last - 1; i++) {
        const [p, middle] = [line[i], at(i * SLICE)];
        // Two more lines between this one and the next, on the round surface.
        for (const part of [0, 1 / 3, 2 / 3]) {
          const [from, to] = [i - 1, i].map((j) => between(line[j], next[j], at(j * SLICE), part));
          if (dot(normalize(sub(to, middle)), eye) > 0.12) view.line(from, to, color, 1.1, { lift: 100 });
        }
      }
    }
  }

  /** Strings, levers and forces around the elbow, from the side. */
  function drawLevers(state) {
    const [elbow, hand] = vectors(arm.joints());
    levers.target = add(elbow, [0.5 * hand[0] - 0.5 * elbow[0], 0.35 * (hand[1] - elbow[1]), 0]);
    levers.clear();
    const flat = (p) => [p[0], p[1], 0];
    levers.line([0, 0, 0], elbow, colors.shape, 9);
    levers.line(elbow, hand, colors.shape, 9);
    const [x, y, , size] = levers.project(elbow);
    levers.push(1, (c) => {
      c.beginPath();
      c.arc(x, y, PULLEY * size, 0, 7);
      c.fillStyle = mix(colors.shape, colors.stage, 0.4);
      c.fill();
    });
    for (const m of [BICEPS, TRICEPS]) {
      const line = vectors(arm.cord(m)).map(flat);
      const color = colors[COLORS[m]];
      levers.path(line, fade(color, 0.45 + 0.55 * state[m][1]), 2 + 4 * state[m][1], { lift: 2 });
      // The lever is the shortest way from the elbow to the last straight piece of the string.
      const [a, b] = line.slice(-2);
      const way = normalize(sub(b, a));
      const foot = add(a, scale(way, dot(sub(elbow, a), way)));
      levers.line(elbow, foot, color, 3, { lift: 3, dash: [2, 5] });
      levers.arrow(b, scale(way, -Math.min(0.17, 1.2e-4 * state[m][4])), color, 3.5, 4);
      levers.text(foot, `${(100 * Math.abs(state[m][5])).toFixed(1)} cm`, { dx: m ? -10 : 10, dy: m ? 16 : -8, align: m ? "right" : "left", color });
    }
    const pull = 9.81 * weight.value;
    if (pull) {
      levers.arrow(hand, [0, -Math.max(0.04, 1.2e-3 * pull), 0], colors.s3, 3.5, 4);
      levers.text(hand, `${Math.round(pull)} N`, { dx: 10, dy: 20, color: colors.s3 });
    }
    levers.dot(elbow, 4, colors.ink, { lift: 5 });
    levers.flush();
  }

  /** Three bars that have to cancel. */
  function drawTorques(state) {
    torques.clear();
    const all = [state[0][4] * state[0][5], state[1][4] * state[1][5], -arm.needed()];
    const most = Math.max(10, ...all.map(Math.abs)) * 1.25;
    const plot = new Plot(torques, { x: [0, 3], y: [-most, most], box: [48, 26, -10, -12] });
    plot.axes({ xs: [], y: "Nm, up bends the elbow" });
    plot.line([[0, 0], [3, 0]], colors.muted, 1);
    ["Biceps", "Triceps", "Gravity"].forEach((name, i) => {
      plot.bar(i + 0.2, i + 0.8, Math.min(0, all[i]), Math.max(0, all[i]), colors[[...COLORS, "s3"][i]]);
      const up = all[i] >= 0;
      plot.label(plot.px(i + 0.5), plot.py(all[i]) + (up ? -7 : 17), all[i].toFixed(1).replace("-", "−"), { align: "center" });
      plot.label(plot.px(i + 0.5), plot.py(0) + (up ? 17 : -7), name, { align: "center", light: true, color: colors.muted });
    });
  }

  function drawPlots(state) {
    arms.clear();
    let plot = new Plot(arms, { x: [0, MOST], y: [-4, 6], box: [36, 26, -12, -36] });
    plot.axes({ x: "Angle of the elbow", y: "cm, up bends the elbow", formatX: degrees });
    plot.line([[0, 0], [MOST, 0]], colors.muted, 1);
    curve.forEach((values, m) => {
      plot.line(Array.from(values, (v, i) => [(MOST * i) / 59, 100 * v]), colors[COLORS[m]], 2.5);
      plot.dot([(arm.angle() * 180) / Math.PI, 100 * state[m][5]], 5, colors[COLORS[m]]);
    });

    past.clear();
    plot = new Plot(past, { x: [-PAST, 0], y: [0, 1.05], box: [44, 14, -12, -36] });
    plot.axes({ x: "Seconds before now", ys: [0, 0.5, 1], formatX: (v) => String(Math.abs(v)), formatY: percent });
    plot.clip(() => {
      for (const m of [TRICEPS, BICEPS]) {
        plot.line(history.map((h) => [h[0] - time, h[1 + 2 * m]]), fade(colors[COLORS[m]], 0.45), 1.5, [3, 4]);
        plot.line(history.map((h) => [h[0] - time, h[2 + 2 * m]]), colors[COLORS[m]], 2.5);
      }
    });

    byLength.clear();
    plot = new Plot(byLength, { x: [0.4, 1.6], y: [0, 1.6], box: [44, 14, -12, -36] });
    plot.axes({ x: "Length of the fibers", formatX: percent, formatY: percent });
    plot.line(curveLength.map(([x, y]) => [x, y]), colors.muted, 2);
    plot.line(curveLength.map(([x, , , rest]) => [x, rest]), colors.muted, 1.5, [5, 5]);
    for (const m of [TRICEPS, BICEPS]) {
      const [, active, long] = state[m];
      const [full] = muscleCurves(long, 0);
      plot.line([[long, 0], [long, full]], fade(colors[COLORS[m]], 0.4), 2);
      plot.dot([long, active * full], 5, colors[COLORS[m]]);
    }

    bySpeed.clear();
    plot = new Plot(bySpeed, { x: [-0.6, 0.6], y: [0, 1.6], box: [44, 14, -12, -36] });
    plot.axes({ x: "Speed of the fibers, to the right: shorter", xs: [-0.5, 0, 0.5], formatX: percent, formatY: percent });
    plot.clip(() => plot.line(curveSpeed, colors.muted, 2));
    for (const m of [TRICEPS, BICEPS]) {
      const [, , , speed] = state[m];
      const at = Math.min(0.6, Math.max(-0.6, speed));
      plot.dot([at, muscleCurves(1, at)[1]], 5, colors[COLORS[m]]);
    }
  }

  function explain(state) {
    const off = Math.abs((arm.angle() * 180) / Math.PI - angle.value);
    const [first, second] = [state[BICEPS][1], state[TRICEPS][1]];
    if (who.value === "signals") {
      return first > 0.1 && second > 0.1
        ? "Both muscles pull, and only the difference of their torques moves the arm. Hit the hand, and it hardly gives way."
        : "Now you send the signals. Try to hold the arm at a right angle. It is not easy, because a fixed signal knows nothing about the weight.";
    }
    if (failing > 0.6 && tension.value >= 15) return "One muscle gives all that it has, but a large part of it only works against the other one. What is left is not enough to bring the arm to this angle. Let both pull less, or take a lighter weight.";
    if (failing > 0.6) return "Too heavy here. One muscle gives all that it has, and the weight still wins. Our arm has only two muscles, and a real one has more that help.";
    if (tension.value >= 15) return "Both muscles pull all the time. The biceps works harder than the weight needs, but the elbow is stiff: hit the hand, and it gives way less.";
    if (off > 4) return "The arm is on its way. The signal comes first (dashed), and the activation follows a bit later. A muscle that gets shorter quickly has less force.";
    if (second > 0.03 && second > first) return "Now gravity bends the elbow, so the triceps has to hold the weight, and the biceps rests.";
    return "The arm holds still, because the torque of the biceps is as large as the one of gravity. The lever of the biceps is about ten times shorter, so it pulls about ten times harder.";
  }

  function draw() {
    const state = [BICEPS, TRICEPS].map((m) => arm.state(m));
    draw3d(state);
    drawLevers(state);
    drawTorques(state);
    drawPlots(state);
    const [one, two] = [arm.sizes(BICEPS), arm.sizes(TRICEPS)];
    const off = Math.max(Math.abs(one[1] - 1), Math.abs(two[1] - 1));
    numbers.set({
      angle: degrees(Math.round((arm.angle() * 180) / Math.PI)),
      biceps: `${Math.round(state[0][4])} N`, triceps: `${Math.round(state[1][4])} N`,
      thick: percent(one[2]), volume: `${(100 * (1 - off)).toFixed(1)} %`, tendon: `${(148 * state[0][6]).toFixed(1)} mm`,
    });
    say(explain(state));
    return state;
  }

  change();
  return {
    redraw: draw,
    frame(passed) {
      // On a slow device, the arm gets slower instead of computing more and more.
      const dt = Math.min(passed, 1 / 30);
      if (playing) {
        clock += dt;
        angle.value = EXERCISE[Math.floor(clock / PAUSE) % EXERCISE.length];
        set();
      }
      arm.push(blow > 0 ? BLOW : 0);
      blow -= dt;
      arm.advance(dt);
      time += dt;
      const state = draw();
      history.push([time, state[0][0], state[0][1], state[1][0], state[1][1]]);
      history = history.filter((h) => time - h[0] < PAST);
      const strongest = Math.max(state[0][1], state[1][1]);
      const off = Math.abs(arm.angle() - radians(angle.value));
      failing = strongest > 0.99 && off > 0.1 ? failing + dt : Math.max(0, Math.min(1, failing) - dt);
    },
  };
}
