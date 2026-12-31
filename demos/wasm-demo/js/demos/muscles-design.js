// How the arm is built, step by step: bones, joints, strings, pulleys, levers, work and flesh.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";
import { percent, split } from "../mesh.js";
import { add, normalize, scale, sub } from "../math.js";
import { even, flesh, places } from "../muscle-arm.js";
import { ArmPicture, ironBall } from "../arm.js";

const [BICEPS, BRACHIALIS, SHORT_TRICEPS] = [2, 3, 5];
/** Radius of the round ends of the bones, which the muscles go around. */
const PULLEYS = [0.038, 0.018];
const SHOULDER = 0.2;
const MOST = 143;
const POINTS = 73;
/** The picture shows these heights when the elbow is bent. */
const [LOW, HIGH] = [-0.53, 0.13];
const [BONES, JOINTS, STRINGS, WRAPS, LEVERS, WORK, FLESH] = [0, 1, 2, 3, 4, 5, 6];
/** Where the name of each muscle stands, in tenths of its length. */
const LABELS = [3, 3, 6, 7, 6, 8];
const cm = (v) => `${(100 * v).toFixed(1)} cm`;
const torque = (v) => `${v.toFixed(1)} Nm`;

export function mount(root, { MuscleArm, muscleNames }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "An arm from the side, with what the current step adds", "tall"), { yaw: 0, pitch: 0, orbit: false });
  const steps = player(left, { label: "Step", interval: 5, onChange: () => (view.dirty = true) });
  const say = caption(left);
  const bar = controls(right);
  const elbow = bar.slider("Bend the elbow", { min: 0, max: MOST, value: 75, format: (v) => `${v}°` }, () => go());
  const weight = bar.slider("Weight in the hand", { min: 0, max: 15, value: 5, format: (v) => `${v} kg` }, () => go());
  const tied = bar.slider("The biceps is tied to the bone", { min: 2.5, max: 14, step: 0.5, value: 4.5, format: (v) => `${v} cm from the elbow` }, () => go());
  const plotted = new View(stage(right, "The moment arm of three muscles for each angle of the elbow", "small"), { flat: true });
  legend(right, [["s1", "Biceps"], ["s3", "Brachialis"], ["s2", "Triceps"]]);
  const numbers = readouts(right, { needed: "Torque that the elbow needs", arm: "Moment arm of the biceps", pull: "Pull of the biceps", way: "It gets shorter by, from straight to bent" });

  const arm = new MuscleArm();
  const picture = new ArmPicture(view, arm);
  const names = muscleNames();
  let curves = [];

  function go() {
    arm.set(weight.value, 0, true);
    arm.attach(BICEPS, tied.value / 100);
    arm.pose(SHOULDER, (elbow.value * Math.PI) / 180);
    curves = [BICEPS, BRACHIALIS, SHORT_TRICEPS].map((m) => arm.elbowCurve(m, POINTS));
    // A straight arm is long, so look from farther away, with room for the heaviest weight.
    const low = Math.min(LOW, places(arm.joints())[1][1] - 0.26);
    view.target = [0.12, (HIGH + low) / 2, 0];
    view.fit = [0.34, (HIGH - low) / 2];
    view.resize();
  }

  /** All lines of the muscles in the colors that they have in this step. */
  function strings(step, active) {
    for (let m = 0; m < active.length; m++) {
      const ends = places(arm.points(m));
      const line = step === STRINGS ? ends : places(arm.line(m));
      const quiet = step === LEVERS && m !== BICEPS;
      const color = step === WORK ? flesh(active[m]) : quiet ? mix(colors.bad, colors.stage, 0.7) : colors.bad;
      view.path(line, color, step === WORK ? 3 + 7 * active[m] : 3, { lift: 200 });
      for (const p of ends) view.dot(p, 4, color, { lift: 210 });
      if (step === WORK) {
        // At different heights, so that the names do not cover each other.
        const at = even(line, 11).points[LABELS[m]];
        const front = [0, 2, 3].includes(m);
        if (active[m] > 0.02) view.text(at, `${names[m]} ${percent(active[m])}`, { dx: front ? 14 : -14, dy: 4, align: front ? "left" : "right" });
      }
    }
  }

  /** The shortest line from the elbow to the line of the biceps, which is its lever. */
  function lever(at) {
    const line = places(arm.line(BICEPS));
    const [from, to] = line.slice(-2);
    const way = normalize(sub(to, from));
    const offset = sub(from, at);
    const far = offset[0] * way[0] + offset[1] * way[1];
    const foot = add(from, scale(way, -far));
    view.line(at, foot, colors.s1, 5, { lift: 300 });
    view.text(foot, cm(Math.abs(arm.momentArms()[2 * BICEPS + 1])), { dx: 12, dy: 18, color: colors.s1 });
    view.arrow(to, scale(way, -0.11), colors.bad, 4, 290);
  }

  function draw() {
    const step = steps.step;
    const [at, hand] = places(arm.joints());
    const active = arm.activations();
    const needed = arm.needed();
    const load = 9.81 * weight.value;
    view.clear();
    picture.draw({ muscles: step === FLESH, load: step >= JOINTS ? weight.value : 0 });
    if (step === JOINTS) {
      for (const [p, k] of [[[0, 0, 0], 0], [at, 1]]) {
        view.dot(p, 8, colors.s3, { lift: 300 });
        view.text(p, `needs ${torque(needed[k])}`, { dx: -14, dy: k ? 24 : 4, align: "right", color: colors.s3 });
      }
      if (load) {
        const from = add(hand, [0, -2 * ironBall(weight.value) - 0.05, 0]);
        view.arrow(from, [0, -0.06, 0], colors.s1, 4, 300);
        view.text(from, `${Math.round(load)} N`, { dx: 12, dy: 22, color: colors.s1 });
      }
    }
    if (step >= WRAPS && step <= LEVERS) {
      [[[0, 0, 0], 0], [at, 1]].forEach(([p, k]) => {
        const [x, y, , size] = view.project(p);
        view.push(150, (c) => {
          c.beginPath();
          c.arc(x, y, PULLEYS[k] * size, 0, 7);
          c.fillStyle = fade(colors.s3, 0.22);
          c.fill();
          c.strokeStyle = colors.s3;
          c.lineWidth = 2;
          c.stroke();
        });
      });
    }
    if (step >= STRINGS && step < FLESH) strings(step, active);
    if (step === LEVERS) lever(at);
    view.flush();

    plotted.clear();
    const plot = new Plot(plotted, { x: [0, MOST], y: [-4, Math.max(6, 100 * Math.max(...curves[0]) + 0.6)], box: [36, 24, -12, -36] });
    plot.axes({ x: "Angle of the elbow", y: "Moment arm in cm", formatX: (v) => `${v}°` });
    plot.line([[0, 0], [MOST, 0]], colors.muted, 1);
    [[0, colors.s1], [1, colors.s3], [2, colors.s2]].forEach(([k, color]) => {
      const curve = Array.from(curves[k], (v, i) => [(MOST * i) / (POINTS - 1), 100 * v]);
      plot.line(curve, color, 2.5);
      plot.dot([elbow.value, 100 * arm.momentArms()[2 * [BICEPS, BRACHIALIS, SHORT_TRICEPS][k] + 1]], 5, color);
    });

    // The area below the curve is how much shorter the muscle gets.
    const turn = (MOST * Math.PI) / 180 / (POINTS - 1);
    const way = curves[0].reduce((sum, v, i) => sum + (i && ((v + curves[0][i - 1]) / 2) * turn), 0);
    numbers.set({ needed: torque(needed[1]), arm: cm(arm.momentArms()[2 * BICEPS + 1]), pull: `${Math.round(arm.forces()[BICEPS])} N`, way: cm(way) });
    say([
      "Bones. Two stiff bodies with a length and a mass. They do not bend, so two angles are enough to say where everything is.",
      "Joints. The shoulder and the elbow are hinges. Gravity wants to turn them, so each one needs a torque that works against it. This is what the muscles have to deliver.",
      "Strings. Each muscle is tied to two bones, or to three. As a straight line, some of them go right through a joint. Bend the elbow all the way, or make it straight.",
      "Pulleys. The round end of a bone keeps the string away. Now it takes the shortest way around the joint, as a real tendon does.",
      "Levers. The torque is the pull times the distance between the string and the joint. This distance is the moment arm. Tie the biceps farther away from the elbow, and it needs less pull, but it has to get much shorter.",
      "Work. There are six muscles for two joints, so there are many ways to hold the weight. The program takes the one with the least effort. Muscles that would pull to the wrong side rest.",
      "Flesh. Only now, the muscles get their shape. Each belly keeps its volume, so a short muscle is a thick one.",
    ][step]);
  }

  go();
  steps.setMax(FLESH);
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty || plotted.dirty) draw();
      view.dirty = plotted.dirty = false;
    },
  };
}
