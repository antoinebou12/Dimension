// A flag on a pole and blocks on the ground in a gusty wind, in 3D.

import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin } from "../cloth-skin.js";
import { boxShape, circle, diskShape } from "../shapes.js";
import { groups } from "../fields.js";
import { Streaks, windName } from "../breeze.js";
import { iconButton } from "../icons.js";
import { sides } from "../sides.js";

const CLOTHS = [["0.06", "Silk, 60 g/m²"], ["0.15", "Cotton, 150 g/m²"], ["0.45", "Canvas, 450 g/m²"]];
/** What each block is, in the order of the simulation. */
const KINDS = ["foam", "foam", "foam", "carton", "carton", "wood"];
const MOVES = { foam: "the foam slides", carton: "the empty boxes tip over", wood: "even the wood slides" };
const [LONG, WIDE] = [2.7, 2.1];
/** Meters of an arrow for each newton on a block. */
const METERS = 0.16;
/** Turns the axis of a disk from Z up to Y. */
const UPRIGHT = [Math.SQRT1_2, -Math.SQRT1_2, 0, 0];

export function mount(root, { WindLab }) {
  const [left, right] = sides(root);
  const canvas = stage(left, "A flag on a pole and blocks on the ground in the wind, in 3D. Drag to turn the view.", "tall grab");
  legend(left, [["s2", "Strong push"], ["s1", "Weak push, and the way of the air"]]);
  const say = caption(left);
  const bar = controls(right);
  const speed = bar.slider("Wind", { min: 0, max: 36, step: 0.5, value: 7, format: (v) => `${v} m/s, ${windName(v)}` }, () => change());
  const way = bar.slider("Direction", { min: -180, max: 180, step: 5, value: 15, format: (v) => `${v}°` }, () => change());
  const gusts = bar.slider("Gusts", { min: 0, max: 0.6, step: 0.05, value: 0.3, format: (v) => `${Math.round(100 * v)} %` }, () => change());
  const cloth = bar.select("Flag", CLOTHS, "0.15", () => change());
  const arrows = bar.toggle("Show the push", true);
  iconButton(bar, "again", "Put the blocks back", () => lab.putBack());
  const numbers = readouts(right, { pressure: "Pressure, ½ ρ u²", flag: "Push on the flag, mean", peak: "Strongest place, mean", time: "Computing time" });

  const view = new View(canvas, { target: [0.05, 1.12, 0], fit: [2.45, 1.62], yaw: -0.42, pitch: 0.2 });
  const solids = new Solids(view);
  const lab = new WindLab(false);
  const limits = groups(lab.blockLimits(), 7);
  const skin = new ClothSkin(lab.triangles(), lab.cloth(), { half: 0.004 });
  const boxes = limits.map(([, , x, y, z]) => boxShape([x / 2, y / 2, z / 2]));
  const pole = diskShape(circle(0.022, 20), 1.31);
  const foot = diskShape(circle(0.2, 32), 0.02);
  const streaks = new Streaks(150, [-LONG, 0.05, -1.9], [LONG, 2.75, 1.9]);
  const watch = new Stopwatch();
  let blocks = [];
  // The pushes jump many times in a second, so the numbers follow them slowly.
  let mean = null;

  function change() {
    lab.set(speed.value, (way.value * Math.PI) / 180, gusts.value, Number(cloth.value));
  }

  function read(time = 0) {
    const pressures = lab.pressures();
    const pushes = lab.pushes();
    const total = [0, 0, 0];
    let peak = 0;
    for (const p of pressures) peak = Math.max(peak, p);
    for (let i = 0; i < pushes.length; i += 6) for (let k = 0; k < 3; k++) total[k] += pushes[i + 3 + k];
    const now = [Math.hypot(...total), peak];
    mean = mean ? mean.map((m, k) => m + Math.min(1, time) * (now[k] - m)) : now;
    // The full color is a third of the push on a piece that faces the wind.
    const full = 0.35 * 1.225 * Math.max(5, speed.value) ** 2;
    skin.move(lab.cloth(), pressures.map((p) => Math.min(1, p / full)));
    blocks = groups(lab.blocks(), 13);
    numbers.set({
      pressure: `${digits(0.5 * 1.225 * speed.value ** 2, 2)} N/m²`,
      flag: `${digits(mean[0], 2)} N`,
      peak: `${digits(mean[1], 2)} N/m²`,
      time: `${digits(watch.value, 2)} ms`,
    });
    const moving = Object.keys(MOVES).filter((kind) => limits.some(([, , , , , slides, tips], i) => KINDS[i] === kind && speed.value > Math.min(slides, tips)));
    const list = moving.map((kind) => MOVES[kind]);
    const text = list.length > 1 ? `${list.slice(0, -1).join(", ")} and ${list.at(-1)}` : list[0];
    say(speed.value < 0.5 ? "Without wind, only gravity pulls on the flag."
      : !text ? "This wind is too weak to move a block. Friction holds all of them."
        : `At this speed, ${text}.${moving.includes("wood") ? "" : " The heavy wood does not care yet."}`);
  }

  function draw() {
    view.clear();
    const ground = mix(colors.stage, colors.muted, 0.12);
    view.polygon([[-LONG, 0, -WIDE], [LONG, 0, -WIDE], [LONG, 0, WIDE], [-LONG, 0, WIDE]], { fill: ground, stroke: colors.line, lift: -2e4 });
    for (let x = -2.5; x <= 2.5; x += 0.5) view.line([x, 0, -WIDE], [x, 0, WIDE], colors.line, 1, { lift: -1e4 });
    for (let z = -2; z <= 2; z += 0.5) view.line([-LONG, 0, z], [LONG, 0, z], colors.line, 1, { lift: -1e4 });
    const paints = { foam: mix(colors.s3, "#ffffff", 0.35), carton: mix(colors.s2, colors.shape, 0.55), wood: mix("#8a5a33", colors.shape, 0.25) };
    const steel = mix(colors.shape, colors.muted, 0.4);
    solids.draw([
      { mesh: foot, place: [-1.53, 0.021, 0], turn: UPRIGHT, color: steel },
      { mesh: pole, place: [-1.53, 1.31, 0], turn: UPRIGHT, color: steel },
      ...blocks.map((b, i) => ({ mesh: boxes[i], place: b.slice(0, 3), turn: b.slice(3, 7), color: paints[KINDS[i]] })),
      { mesh: skin, color: mix(colors.s1, "#ffffff", 0.45), core: colors.s2 },
    ], { shadows: true });
    streaks.draw(view, { strength: 0.6 });
    if (arrows.checked) {
      for (const block of blocks) {
        const force = block.slice(10);
        const size = Math.hypot(...force);
        if (size > 0.2) view.arrow(block.slice(0, 3), force.map((f) => (f / size) * METERS * Math.min(6, size)), colors.s2, 3, 5);
      }
    }
    // Where the wind goes to, as an arrow on the ground.
    if (speed.value > 0) {
      const angle = (way.value * Math.PI) / 180;
      const along = [Math.cos(angle), 0, Math.sin(angle)];
      const start = along.map((a, k) => [-0.75, 0.01, 1.1][k] - 0.35 * a);
      view.arrow(start, along.map((a) => 0.7 * a), colors.ink, 3, -500);
      view.text([-0.75, 0.01, 1.1], "Wind", { dx: 0, dy: 20, align: "center" });
    }
    view.flush();
  }

  change();
  // The first picture already shows a flag that waves.
  for (let i = 0; i < 70; i++) lab.step(1 / 60);
  lab.putBack();
  read();
  return {
    redraw: draw,
    frame(dt) {
      const time = Math.min(dt, 1 / 30);
      watch.run(() => lab.step(time));
      streaks.move(time, (places) => lab.air(places));
      read(time);
      draw();
    },
  };
}
