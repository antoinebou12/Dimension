// A pad with ends in 3D: the pressure of the oil as a hill on it, and the oil that leaves at the sides.

import { LIGHT, View, colors, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { sides } from "../sides.js";
import { groups } from "../fields.js";
import { Skin, Solids } from "../solids.js";
import { ClothSkin, sphere } from "../cloth-skin.js";
import { boxShape } from "../shapes.js";

const HURRY = 10;
/** Units of the picture for a meter along the pad, and for a meter of the gap. */
const LONG = 25;
const TALL = 5200;
const THICK = 0.13;
/** Height of the upper side of the runner, and half of its length. */
const BELT = 0.22;
const PLATE = 1.9;
const MARKS = 9;
/** The hill is never higher than this, and one N/mm² is at most this high. */
const HIGHEST = 1.05;
const NEWTONS = 0.5;
const RATIOS = Array.from({ length: 27 }, (_, i) => 0.25 * 2 ** (i / 4.4));
const BOX = [[0, 4, 6, 2], [0, 1, 5, 4], [0, 2, 3, 1], [1, 3, 7, 5], [2, 6, 7, 3], [4, 5, 7, 6]];
const quads = (faces) => faces.flatMap(([a, b, c, d]) => [a, b, c, a, c, d]);
const speedOf = (v) => 10 ** v;

/** A box whose eight corners move. `at(x, y, z)` gives them, with 0 or 1 for each side. */
class Box {
  constructor(at, faces = BOX) {
    this.skin = new Skin(quads(faces), faces.flatMap(() => [0, 0]), this.corners(at));
  }

  corners(at) {
    return Float32Array.from(Array.from({ length: 8 }, (_, i) => at(i & 1, (i >> 1) & 1, i >> 2)).flat());
  }

  move(at) {
    this.skin.move(this.corners(at));
    return this.skin;
  }
}

export function mount(root, { OilPad, padWidthCurve }) {
  const [left, right] = sides(root);
  const canvas = stage(left, "A pad above a moving runner in 3D, with the pressure as a colored hill. Drag to turn it.", "tall grab");
  legend(left, [["s2", "High pressure"], ["s1", "Oil that leaves at the sides"], ["low", "Load"]]);
  const say = caption(left);
  const bar = controls(right);
  const width = bar.slider("Width of the pad", { min: 3, max: 24, step: 1, value: 8, format: (v) => `${v} cm` }, () => build());
  const load = bar.slider("Load", { min: 0.5, max: 8, step: 0.5, value: 3, format: (v) => `${v.toFixed(1)} kN` }, () => change());
  const speed = bar.slider("Speed of the runner", { min: -2, max: 1.3, step: 0.05, value: 0.3, format: (v) => `${digits(speedOf(v), 2)} m/s` }, () => change());
  const wedge = bar.slider("Tilt of the pad", { min: 0, max: 60, step: 1, value: 25, format: (v) => `${v} µm` }, () => change());
  const numbers = readouts(right, {
    gap: "Smallest gap", peak: "Highest pressure", leak: "Lost at the sides", friction: "Friction coefficient", share: "Carries, of an endless pad",
  });
  const chart = stage(right, "How much a pad carries compared with an endless one, against its width", "low");

  const view = new View(canvas, { target: [0, 0.62, 0], yaw: -0.6, pitch: 0.4 });
  const solids = new Solids(view);
  const plot = new View(chart, { flat: true });
  const drop = sphere(0.028, 10, 14);
  let pad = null;
  let state = {};
  let shapes = null;
  let drops = [];
  let due = 0;
  let curve = [];
  let entry = 0;
  let age = 1;
  let way = 0;

  function build() {
    const lowest = pad?.state()[0] ?? 60e-6;
    pad?.free();
    pad = new OilPad(width.value / 100, lowest);
    change();
    const { columns, rows } = pad;
    const half = (LONG * pad.length) / 2;
    const side = (LONG * width.value) / 200;
    const deep = Math.max(1, side + 0.4);
    if (shapes) [shapes.belt, shapes.mark, shapes.pad.skin, shapes.oil.skin, shapes.shadow.skin, shapes.hill].forEach((mesh) => solids.free(mesh));
    const triangles = [];
    for (let j = 0; j + 1 < rows; j++) {
      for (let i = 0; i + 1 < columns; i++) {
        const k = j * columns + i;
        triangles.push(k, k + columns, k + 1, k + 1, k + columns, k + columns + 1);
      }
    }
    const unit = (x, y, z) => [x, y, z];
    shapes = {
      half, side, deep,
      belt: boxShape([PLATE, 0.08, deep]),
      mark: boxShape([0.007, 0.002, deep - 0.01]),
      pad: new Box(unit),
      oil: new Box(unit),
      // Only the three sides that face the light, so that nothing is covered twice.
      shadow: new Box(unit, BOX.slice(3)),
      hill: new ClothSkin(new Uint32Array(triangles), new Float32Array(3 * columns * rows), { half: 0.002 }),
    };
    drops = [];
    view.fit = [1.5 + 0.62 * deep, 0.85 + 0.42 * deep];
    view.resize();
  }

  function change() {
    pad.set(1000 * load.value, speedOf(speed.value), 0.05, wedge.value / 1e6, 1e-6);
  }

  function read() {
    const [gap, , byOil, , friction, sinks] = pad.state();
    const pressures = pad.pressures();
    const { columns } = pad;
    const leak = pad.sideLeak();
    const endless = pad.endlessLoad;
    let peak = 0;
    for (const p of pressures) peak = Math.max(peak, p);
    const share = endless > 0 ? Math.min(1, byOil / endless) : 0;
    const lost = 2 * leak.reduce((a, b) => a + b, 0) * (pad.length / (columns - 1));
    state = { gap, pressures, columns, rows: pad.rows, leak, gaps: pad.gaps(), peak, share };
    numbers.set({
      gap: `${digits(1e6 * gap, 2)} µm`,
      peak: `${digits(peak / 1e6, 2)} N/mm²`,
      share: wedge.value > 0 ? `${(100 * share).toFixed(0)} %` : "–",
      leak: `${digits(1e6 * lost, 2)} cm³/s`,
      friction: digits(friction, 2),
    });
    const ratio = width.value / (100 * pad.length);
    say(Math.abs(sinks) > 0.02 * gap
      ? `The pad ${sinks > 0 ? "sinks" : "rises"} until the volume below the hill is the load.`
      : wedge.value === 0 ? "A flat gap makes no hill. The oil just passes through, and the pad has sunk onto the bumps."
        : ratio < 0.8 ? "Most of the oil takes the short way out to the sides, so the pressure stays a narrow ridge. The pad has to come down very low to make enough of it."
          : ratio > 2 ? "The middle of such a wide pad does not feel the sides. There, the hill has the same shape as in the cut below."
            : "In the middle the oil is under pressure, and at all four edges it is not. So a part of it leaves at the sides.");
  }

  /** Drops that leave at the sides, more of them where more oil gets out, and then ride on the runner. */
  function spill(dt) {
    const { half, side, deep } = shapes;
    const { leak, columns } = state;
    const all = leak.reduce((a, b) => a + b, 0);
    const most = Math.max(...leak);
    const ride = 0.55 * speedOf(speed.value) ** 0.4;
    due = most > 0 ? Math.min(due + 55 * dt, 6) : 0;
    for (; due >= 1; due--) {
      let left = Math.random() * all;
      const i = Math.max(0, leak.findIndex((share) => (left -= share) <= 0));
      const sign = drops.length % 2 ? 1 : -1;
      drops.push({ x: -half + (2 * half * (i + Math.random() - 0.5)) / (columns - 1), z: sign * side, away: sign * (0.1 + 0.4 * (leak[i] / most)) });
    }
    for (const d of drops) {
      d.x += ride * dt;
      d.z += d.away * dt;
    }
    drops = drops.filter((d) => d.x < PLATE - 0.03 && Math.abs(d.z) < deep - 0.03);
  }

  function draw() {
    view.clear();
    const { columns, rows, gaps, pressures, peak } = state;
    const { half, side, deep } = shapes;
    const over = (end) => BELT + TALL * gaps[end ? columns - 1 : 0];
    const steel = mix(colors.shape, colors.stage, 0.15);
    const rubber = mix(colors.shape, colors.stage, 0.55);
    const corner = (x, y, z) => [x ? half : -half, over(x) + y * THICK, z ? side : -side];
    const items = [
      { mesh: shapes.belt, place: [0, BELT - 0.08, 0], color: rubber },
      {
        mesh: shapes.shadow.move((x, y, z) => {
          const p = corner(x, y, z);
          const down = (p[1] - BELT) / LIGHT[1];
          return [p[0] - LIGHT[0] * down, BELT + 0.004, p[2] - LIGHT[2] * down];
        }),
        color: mix(rubber, "#000000", 0.3),
      },
      { mesh: shapes.oil.move((x, y, z) => [0.99 * (x ? half : -half), y ? over(x) : BELT, 0.99 * (z ? side : -side)]), color: mix(colors.s2, colors.stage, 0.55) },
      { mesh: shapes.pad.move(corner), color: steel },
    ];
    for (let k = 0; k < MARKS; k++) {
      const spacing = (2 * PLATE) / MARKS;
      items.push({ mesh: shapes.mark, place: [-PLATE + 0.015 + ((way + k * spacing) % (2 * PLATE - 0.03)), BELT + 0.004, 0], color: mix(rubber, colors.ink, 0.35) });
    }
    for (const d of drops) items.push({ mesh: drop, place: [d.x, BELT + 0.025, d.z], color: colors.s1 });

    const scale = Math.min(NEWTONS / 1e6, HIGHEST / Math.max(peak, 1));
    const at = (i, j) => {
      const part = i / (columns - 1);
      return [half * (2 * part - 1), over(0) + part * (over(1) - over(0)) + THICK + 0.008 + scale * pressures[j * columns + i], side * ((2 * j) / (rows - 1) - 1)];
    };
    const places = new Float32Array(3 * columns * rows);
    for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) places.set(at(i, j), 3 * (j * columns + i));
    if (peak > 1e4) {
      shapes.hill.move(places, Float32Array.from(pressures, (p) => p / peak));
      items.push({ mesh: shapes.hill, color: mix(colors.s1, colors.stage, 0.35), core: colors.s2 });
    }
    solids.draw(items, { shadows: true });

    const node = pressures.indexOf(peak);
    const top = peak > 1e4 ? at(node % columns, Math.floor(node / columns)) : [0, over(0) + THICK, 0];
    const long = 0.22 + 0.05 * load.value;
    view.arrow([top[0], top[1] + 0.06 + long, 0], [0, -long, 0], colors.low, 4, 2);
    view.text([top[0], top[1] + 0.06 + long, 0], `${load.value.toFixed(1)} kN`, { dx: 9, dy: 4 });
    view.arrow([-PLATE + 0.1, BELT, deep - 0.12], [0.7, 0, 0], colors.ink, 2.5, 2);
    view.text([-PLATE + 0.8, BELT, deep - 0.12], `${digits(speedOf(speed.value), 2)} m/s`, { dx: 8, dy: 5 });
    const edge = [half + 0.05, 0, side];
    view.line([edge[0], BELT, edge[2]], [edge[0], over(1), edge[2]], colors.ink, 2, { lift: 2 });
    view.text([edge[0], (BELT + over(1)) / 2, edge[2]], `${digits(1e6 * state.gap, 2)} µm`, { dx: 7, dy: 4 });
    view.flush();
  }

  function drawChart() {
    plot.clear();
    const axes = new Plot(plot, { x: [RATIOS[0], RATIOS.at(-1)], y: [0, 1], log: true, box: [44, 28, -12, -38] });
    axes.axes({
      x: "Width of the pad divided by its length", y: "Load, compared with an endless pad",
      xs: [0.25, 0.5, 1, 2, 4, 8, 16].filter((v) => v < RATIOS.at(-1)), formatX: String, ys: [0, 0.25, 0.5, 0.75, 1], formatY: (v) => `${100 * v} %`,
    });
    axes.line(curve, colors.s3, 2.5);
    if (wedge.value > 0) axes.dot([width.value / (100 * pad.length), state.share], 7, colors.s2);
  }

  build();
  pad.settle();
  read();
  return {
    redraw() {
      draw();
      drawChart();
    },
    frame(dt) {
      pad.step(HURRY * dt);
      way += dt * 0.55 * speedOf(speed.value) ** 0.4;
      read();
      spill(dt);
      // The curve depends on how much the gap narrows, which changes while the pad moves.
      const now = 1 + wedge.value / 1e6 / state.gap;
      age += dt;
      if (age > 0.25 && Math.abs(now / entry - 1) > 0.01) {
        curve = groups(new Float64Array(RATIOS.flatMap((r) => [r, 0])), 2);
        padWidthCurve(Math.min(100, Math.max(1.001, now)), new Float64Array(RATIOS)).forEach((share, i) => (curve[i][1] = share));
        [entry, age] = [now, 0];
      }
      draw();
      drawChart();
    },
  };
}
