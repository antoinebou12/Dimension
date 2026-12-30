// A suction cup on a plate in 3D. One looks through the rubber at the rim and at the air that is left.

import { View, colors, fade, mix } from "../view.js";
import { digits, legend, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { sphere } from "../cloth-skin.js";
import { boxShape, circle, diskShape } from "../shapes.js";
import { Plot } from "../plot.js";
import { cross, normalize, sub } from "../math.js";
import { groups } from "../fields.js";
import { HeldCup, duration } from "../suction.js";
import { sides } from "../sides.js";

const SECTORS = 48;
const RINGS = 10;
/** Lengths of the picture in cm: an arrow for 1 N of the pull, and one for the full pressure of the air. */
const [NEWTON, OUTSIDE] = [0.0062, 1.7];
const FULL = 101325;
/** The dome is less than a centimeter high and the rim lifts even less, so the picture shows both larger. */
const [TALLER, LARGER] = [2.5, 5];
const DOTS = 170;
const UPRIGHT = [Math.SQRT1_2, -Math.SQRT1_2, 0, 0];

export function mount(root, wasm) {
  const [left, right] = sides(root);
  const canvas = stage(left, "A suction cup on a plate in 3D, with the push along its rim in color. Drag to turn it.", "tall grab");
  legend(left, [["s2", "Push of the air, and the pull"], ["seq-1", "The rim presses hard"], ["bad", "The rim has lifted"], ["s1", "Air below the cup"]]);
  const cup = new HeldCup(right, wasm, { force: 190, angle: 50, plate: "1" });
  const chart = stage(right, "The strongest pull that the cup can take, over time", "low");
  const view = new View(canvas, { target: [0.4, 1.9, 0], fit: [6.3, 3.7], yaw: 0.45, pitch: 0.3 });
  const plot = new View(chart, { flat: true });
  const solids = new Solids(view);
  const plate = boxShape([8.5, 0.35, 6]);
  const knob = sphere(0.55);
  const stem = diskShape(circle(0.32, 24), 0.5);
  // Fixed places for the air: an angle, a distance from the middle and a height, each from 0 to 1.
  const dots = Array.from({ length: DOTS }, (_, i) => [0.754877 * i, 0.569840 * i, 0.618034 * i].map((v) => v % 1));
  let past = [];
  let future = [];
  let clock = 0;

  /** How far the cup has gone away after it came off, in cm along the pull. */
  function away() {
    const angle = (cup.angle.value * Math.PI) / 180;
    const way = Math.min(5, 26 * cup.gone ** 2);
    return [way * Math.sin(angle) + 100 * cup.slid, way * Math.cos(angle), 0];
  }

  function draw() {
    view.clear();
    const off = cup.hold === "off";
    const radius = cup.radius.value;
    const dome = 100 * TALLER * cup.dome;
    const [ax, ay] = away();
    const rim = groups(cup.lab.rim(SECTORS), 2);
    const lift = (j) => Math.min(1.2, 100 * LARGER * rim[j % SECTORS][1]);
    const turn = (j) => (2 * Math.PI * j) / SECTORS;
    // A point of the rubber: `s` from the middle to the rim, and the number of the direction.
    const skin = (s, j, out = 0) => [
      ax + s * (radius + out) * Math.cos(turn(j)),
      ay + dome * (1 - s * s) + lift(j) * s * s + 0.12 + out,
      s * (radius + out) * Math.sin(turn(j)),
    ];
    const top = [ax, ay + dome + 0.12, 0];
    const hand = [ax, ay + dome + Math.max(cup.handle.value - 100 * cup.dome, 0.6), 0];

    const steel = mix(colors.shape, colors.muted, 0.35);
    const long = (hand[1] - top[1]) / 2;
    solids.draw([
      { mesh: plate, place: [0.5, -0.35, 0], color: mix(colors.stage, colors.muted, 0.22) },
      { mesh: stem, place: [ax, (hand[1] + top[1]) / 2, 0], turn: UPRIGHT, color: steel },
      { mesh: knob, place: hand, color: steel },
    ], { shadows: true });
    // A soft shadow of the cup on the plate.
    const ring = (r, height = 0) => Array.from({ length: SECTORS }, (_, j) => [ax + r * Math.cos(turn(j)), height, r * Math.sin(turn(j))]);
    view.polygon(ring(radius * 1.2).map(([x, y, z]) => [x - 0.4 * ay - 0.12, y, z - 0.5 * ay - 0.15]), { fill: `rgba(0, 0, 0, ${0.16 / (1 + 0.5 * ay)})`, lift: -900 });

    // The rim on the plate: the color is the push, and where it has lifted, the plate is red.
    const most = (cup.best / (2 * Math.PI * (radius / 100))) * 1.3;
    if (!off) {
      const [inner, outer] = [ring(radius * 0.97, 0.01), ring(radius * 1.17, 0.01)];
      for (let j = 0; j < SECTORS; j++) {
        const k = (j + 1) % SECTORS;
        const [push, up] = rim[j];
        const color = up > 0 ? colors.bad : mix(mix(colors["seq-0"], colors.stage, 0.3), colors["seq-1"], Math.min(1, push / most));
        view.polygon([inner[j], outer[j], outer[k], inner[k]], { fill: color, stroke: color, lift: -800 });
      }
    }

    // The air below the cup. A dot that is there from the start stays, and a leak adds more of them.
    if (!off) {
      const count = Math.round(DOTS * Math.min(1, cup.share));
      for (const [a, b, c] of dots.slice(0, count)) {
        const s = 0.93 * Math.sqrt(b);
        const angle = 2 * Math.PI * a + 0.1 * Math.sin(clock + 9 * c);
        view.dot([ax + s * radius * Math.cos(angle), 0.08 + (0.1 + 0.8 * c) * dome * (1 - s * s), s * radius * Math.sin(angle)], 2.2, colors.s1, { ring: false, lift: -50 });
      }
    }

    // Rubber that one can look through, with light on it.
    const rubber = mix(colors.s3, colors.shape, 0.1);
    for (let i = 0; i < RINGS; i++) {
      for (let j = 0; j < SECTORS; j++) {
        const [s, t] = [i / RINGS, (i + 1) / RINGS];
        const corners = i === 0 ? [skin(0, j), skin(t, j + 1), skin(t, j)] : [skin(s, j), skin(s, j + 1), skin(t, j + 1), skin(t, j)];
        const normal = normalize(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
        const color = view.shade(rubber, normal);
        view.polygon(corners, { fill: fade(color, 0.56), stroke: fade(color, 0.3), width: 0.5 });
      }
    }
    view.path(Array.from({ length: SECTORS + 1 }, (_, j) => skin(1, j, 0.05)), mix(rubber, colors.ink, 0.3), 5);

    // The air outside pushes harder than the one inside. The arrows show the difference.
    const difference = (OUTSIDE * (FULL - cup.inside)) / FULL;
    if (!off && difference > 0.08) {
      for (const [s, count] of [[0.42, 6], [0.8, 12]]) {
        for (let n = 0; n < count; n++) {
          const j = (SECTORS / count) * (n + 0.5);
          const foot = skin(s, Math.floor(j), 0.08);
          // The slope of the dome gives the direction.
          const slope = (2 * dome * s) / radius; // of the picture, so that each arrow stands on it
          const normal = normalize([slope * Math.cos(turn(Math.floor(j))), 1, slope * Math.sin(turn(Math.floor(j)))]);
          view.arrow(foot.map((v, k) => v + difference * normal[k]), normal.map((v) => -difference * v), colors.s2, 2, 2);
        }
      }
    }

    // Air that comes in where the rim has lifted.
    if (!off) {
      for (let j = 0; j < SECTORS; j += 2) {
        if (rim[j][1] <= 0) continue;
        const phase = (1.6 * clock + 0.37 * j) % 1;
        const r = radius * (1.65 - 0.85 * phase);
        const at = [ax + r * Math.cos(turn(j)), 0.18, r * Math.sin(turn(j))];
        view.arrow(at, [-0.9 * Math.cos(turn(j)), 0, -0.9 * Math.sin(turn(j))], fade(colors.s1, Math.sin(Math.PI * phase)), 2.5, 1);
      }
    }

    const angle = (cup.angle.value * Math.PI) / 180;
    const pull = NEWTON * cup.force.value;
    if (!off && pull > 0.05) {
      const vector = [pull * Math.sin(angle), pull * Math.cos(angle), 0];
      view.arrow(hand, vector, colors.s2, 6, 60);
      view.text(hand.map((v, k) => v + vector[k]), `${cup.force.value} N`, { dx: 12, dy: 0 });
    }
    view.flush();
  }

  /** The cup gets weaker while air leaks in. It opens when it is as strong as the pull. */
  function drawChart() {
    plot.clear();
    const all = [...past, ...future];
    const end = Math.max(1e-3, all.at(-1)[0]) * 1.06;
    const high = Math.max(cup.force.value, ...all.map((p) => p[1])) * 1.15 || 1;
    const axes = new Plot(plot, { x: [0, end], y: [0, high], box: [52, 26, -16, -38] });
    axes.axes({ x: "Time since the press", y: "Strongest pull that it can take, in N", formatX: (v) => (v === 0 ? "0" : duration(v)) });
    axes.clip(() => {
      axes.line(future, fade(colors.s3, 0.55), 2, [5, 5]);
      axes.line(past, colors.s3, 3);
      axes.line([[0, cup.force.value], [end, cup.force.value]], colors.s2, 2.5);
    });
    axes.label(axes.left + 8, axes.py(cup.force.value) - 8, `your pull, ${digits(cup.force.value, 3)} N`, { color: colors.s2 });
    if (past.length) axes.dot(past.at(-1), 6, cup.hold === "off" ? colors.bad : colors.s3);
  }

  function plan() {
    if (!cup.changed) return;
    cup.changed = false;
    if (cup.time === 0) past = [];
    if (cup.hold !== "off") future = groups(cup.lab.future(45), 2);
  }

  plan();
  return {
    redraw() {
      draw();
      drawChart();
    },
    frame(dt) {
      clock += dt;
      const more = cup.frame(dt);
      plan();
      if (cup.hold === "off") {
        if (past.length && past.at(-1)[1] > 0) past.push([cup.time, 0]);
        future = [];
        // After a while, somebody presses it on again.
        if (cup.gone > 2.6) cup.press();
      } else if (past.at(-1)?.[0] !== cup.time) {
        past.push([cup.time, cup.limit]);
        if (past.length > 1500) past = past.filter((_, i) => i % 2 === 0);
        future = future.filter(([t]) => t > cup.time);
      }
      if (more || view.dirty || plot.dirty) {
        draw();
        drawChart();
      }
      view.dirty = plot.dirty = false;
    },
  };
}
