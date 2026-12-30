// A cut through a pad that floats on oil, with the pressure below it and the Stribeck curve.

import { View, colors, draggable, fade, mix, sequential } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";

/** The pad reacts this much faster on the page than in truth. */
const HURRY = 10;
/** Pixels for one meter of the gap. The length of the pad always fills the picture. */
const TALL = 1.5e6;
const PAD = 26;
const LEVELS = 9;
const SPEEDS = [1e-4, 20];
const BANDS = [["Boundary", "low"], ["Mixed", "s2"], ["Full film", "s1"]];

const microns = (x) => `${digits(1e6 * x, 2)} µm`;
const speedOf = (v) => 10 ** v;

/** Bumps of a rough surface at a place, as a sum of waves. Only for the picture. */
const bumps = (x, seed) => [1.9, 3.1, 5.3, 8.7].reduce((sum, w, i) => sum + Math.sin(w * x + seed * (i + 1.3)) / (1.15 + 0.35 * i), 0) / 1.35;

export function mount(root, { OilPad }) {
  const canvas = stage(root, "A cut through a tilted pad above a moving runner, with the oil between them and its pressure");
  const chart = stage(root, "The Stribeck curve: friction against the speed, with the pad as a dot");
  chart.style.marginTop = "0.75rem";
  legend(root, [["s2", "Pressure of the oil"], ["s1", "Speed of the oil"], ["low", "Load"], ["shape", "Pad and runner"]]);
  const say = caption(root);
  const bar = controls(root);
  const speed = bar.slider("Speed of the runner", { min: -4, max: 1.3, step: 0.05, value: 0, format: (v) => `${digits(speedOf(v), 2)} m/s` }, change);
  const load = bar.slider("Load", { min: 0.2, max: 4, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)} N/mm²` }, change);
  const oil = bar.slider("Thickness of the oil", { min: 5, max: 200, step: 5, value: 50, format: (v) => `${v} mPa·s` }, change);
  const wedge = bar.slider("Tilt of the pad", { min: -20, max: 60, step: 1, value: 25, format: (v) => `${v} µm` }, change);
  const rough = bar.slider("Roughness", { min: 0.2, max: 3, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)} µm` }, change);
  const numbers = readouts(root, {
    regime: "Regime", gap: "Smallest gap", ratio: "Gap / roughness", peak: "Highest pressure", bumps: "Carried by bumps", friction: "Friction coefficient",
  });

  const view = new View(canvas, { flat: true });
  const plot = new View(chart, { flat: true });
  const pad = new OilPad(0, 60e-6);
  let axes = null;
  let curve = [];
  let way = 0;
  let state = {};
  let known = "";
  let first = true;

  function change() {
    // The load is in newtons for one meter of width here.
    pad.set(load.value * 1e6 * pad.length, speedOf(speed.value), oil.value / 1000, wedge.value / 1e6, rough.value / 1e6);
    if (first) pad.settle();
    first = false;
    // The curve does not depend on the speed, so it only changes with the other sliders.
    const key = [load.value, oil.value, wedge.value, rough.value].join();
    if (key !== known) curve = groups(pad.stribeck(...SPEEDS, 90), 4);
    known = key;
  }

  function read() {
    const [gap, ratio, byOil, byBumps, friction, sinks] = pad.state();
    const pressures = pad.pressures();
    state = { gap, ratio, friction, sinks, pressures, peak: Math.max(...pressures), regime: pad.regime(), part: byBumps / (byOil + byBumps) };
    numbers.set({
      regime: state.regime,
      gap: microns(gap),
      ratio: digits(ratio, 2),
      peak: `${digits(state.peak / 1e6, 2)} N/mm²`,
      bumps: `${(100 * state.part).toFixed(0)} %`,
      friction: digits(friction, 2),
    });
    say(Math.abs(sinks) > 0.02 * gap
      ? sinks > 0 ? "The load is larger than the push of the oil, so the pad sinks. The gap gets smaller, and that raises the pressure."
        : "The oil pushes more than the load, so the pad rises until both are equal."
      : wedge.value <= 0 ? "Without a gap that gets narrower, sliding makes no pressure. The pad has sunk down, and only the bumps carry it."
        : state.regime === "Full film" ? "The oil carries the whole load, and nothing touches. All friction comes from shearing the oil, so it grows with the speed."
          : state.regime === "Mixed" ? "The gap is only a few times as high as the bumps. The highest ones touch, and here friction changes the most."
            : "The lower edge of the pad rubs on the runner. Slide faster, or take thicker oil, and it lifts off.");
  }

  function drawPad() {
    const c = view.context;
    view.clear();
    const { width, height } = view;
    const narrow = width < 520;
    const [left, right] = [narrow ? 24 : 70, width - (narrow ? 24 : 70)];
    const ground = height - 46;
    const gaps = pad.gaps();
    const n = gaps.length;
    const x = (i) => left + (i / (n - 1)) * (right - left);
    const y = (h) => ground - TALL * h;

    // The runner, with marks that show its motion. They are slower than in truth when it runs fast.
    c.fillStyle = mix(colors.shape, colors.stage, 0.35);
    c.fillRect(0, ground, width, 22);
    c.strokeStyle = colors.muted;
    c.lineWidth = 2;
    c.beginPath();
    for (let at = (way % 40) - 40; at < width + 40; at += 40) {
      c.moveTo(at, ground + 20);
      c.lineTo(at + 12, ground + 2);
    }
    c.stroke();

    // Oil, darker where its pressure is higher.
    const most = Math.max(state.peak, 1);
    for (let i = 0; i + 1 < n; i++) {
      c.beginPath();
      c.moveTo(x(i), ground);
      c.lineTo(x(i), y(gaps[i]));
      c.lineTo(x(i + 1) + 0.6, y(gaps[i + 1]));
      c.lineTo(x(i + 1) + 0.6, ground);
      c.fillStyle = mix(colors.stage, colors.s2, 0.1 + 0.5 * ((state.pressures[i] + state.pressures[i + 1]) / 2 / most));
      c.fill();
    }

    // How fast the oil moves at some places, from the runner to the pad.
    const fastest = speedOf(speed.value);
    const long = Math.min(70, 0.11 * (right - left));
    for (const part of [0.08, 0.3, 0.52, 0.74]) {
      const i = Math.round(part * (n - 1));
      const tall = TALL * gaps[i];
      if (tall < 14) continue;
      const speeds = pad.oilSpeeds(i, LEVELS);
      const at = (k) => [x(i) + (long * speeds[k]) / fastest, ground - (tall * k) / (LEVELS - 1)];
      c.beginPath();
      c.moveTo(x(i), ground);
      for (let k = 0; k < LEVELS; k++) c.lineTo(...at(k));
      c.closePath();
      c.fillStyle = fade(colors.s1, 0.22);
      c.fill();
      c.beginPath();
      for (let k = 0; k < LEVELS; k++) {
        const [px, py] = at(k);
        c.moveTo(x(i), py);
        c.lineTo(px, py);
      }
      c.strokeStyle = colors.s1;
      c.lineWidth = 1.5;
      c.stroke();
    }

    // The pad.
    const top = (i) => y(gaps[i]) - PAD;
    c.beginPath();
    c.moveTo(x(0), y(gaps[0]));
    c.lineTo(x(n - 1), y(gaps[n - 1]));
    c.lineTo(x(n - 1), top(n - 1));
    c.lineTo(x(0), top(0));
    c.closePath();
    c.fillStyle = mix(colors.shape, colors.stage, 0.1);
    c.fill();
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.5;
    c.stroke();

    // The pressure stands on the pad. Its area is the load that the oil carries.
    const room = Math.max(30, Math.min(top(0), top(n - 1)) - 74);
    const high = Math.min(room, 62 * (state.peak / 1e6));
    const hill = (i) => top(i) - 5 - (high * state.pressures[i]) / most;
    c.beginPath();
    for (let i = 0; i < n; i++) c.lineTo(x(i), hill(i));
    for (let i = n - 1; i >= 0; i--) c.lineTo(x(i), top(i) - 5);
    c.closePath();
    c.fillStyle = fade(colors.s2, 0.28);
    c.fill();
    c.beginPath();
    for (let i = 0; i < n; i++) c.lineTo(x(i), hill(i));
    c.strokeStyle = colors.s2;
    c.lineWidth = 2.5;
    c.stroke();
    const peak = state.pressures.indexOf(state.peak);
    if (state.peak > 1e4) label(c, x(peak), hill(peak) - 9, `${digits(state.peak / 1e6, 2)} N/mm²`, { color: colors.s2, align: "center" });

    // The load.
    const middle = (left + right) / 2;
    const tip = hill(Math.round((n - 1) / 2)) - (peak ? 26 : 8);
    const size = 14 + 9 * load.value;
    const from = Math.max(16, tip - size);
    c.beginPath();
    c.moveTo(middle, from);
    c.lineTo(middle, tip - 8);
    c.strokeStyle = colors.low;
    c.lineWidth = 4;
    c.stroke();
    c.beginPath();
    c.moveTo(middle, tip);
    c.lineTo(middle - 8, tip - 11);
    c.lineTo(middle + 8, tip - 11);
    c.fillStyle = colors.low;
    c.fill();
    label(c, middle + 12, Math.max(from + 6, 22), "load", { color: colors.low });

    // The scale of the gap.
    const scale = TALL * 5e-5;
    c.beginPath();
    c.moveTo(right + 10, ground);
    c.lineTo(right + 10, ground - scale);
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.5;
    c.stroke();
    label(c, narrow ? right + 6 : right + 16, ground - scale / 2 + 4, "50 µm", { light: true, align: narrow ? "right" : "left" });
    label(c, narrow ? 10 : left - 58, ground + 39, "The runner moves this way →", { light: true, color: colors.muted });
    if (!narrow) label(c, right + 58, ground + 39, `Time runs ${HURRY} times faster`, { light: true, color: colors.muted, align: "right" });
    magnifier(c, narrow ? 62 : 86, narrow ? 54 : 68, narrow ? 40 : 54);
  }

  /** A look at the smallest gap, in a scale where the bumps are visible. */
  function magnifier(c, cx, cy, radius) {
    const pixel = radius / 7; // for one roughness
    const half = Math.min(radius * 0.72, (pixel * state.ratio) / 2);
    const surface = (seed, shift) => (px) => 0.7 * pixel * bumps((px + shift) / 11, seed);
    const shift = way * 0.7;
    const [upper, lower] = [surface(1, 0), surface(4, -shift)];
    c.save();
    c.beginPath();
    c.arc(cx, cy, radius, 0, 7);
    c.fillStyle = mix(colors.stage, colors.s2, 0.14);
    c.fill();
    c.clip();
    for (const [side, bump, color] of [[-1, upper, mix(colors.shape, colors.stage, 0.1)], [1, lower, mix(colors.shape, colors.stage, 0.35)]]) {
      c.beginPath();
      c.moveTo(cx - radius, cy + side * 2 * radius);
      for (let px = -radius; px <= radius; px += 2) c.lineTo(cx + px, cy + side * half + bump(px));
      c.lineTo(cx + radius, cy + side * 2 * radius);
      c.closePath();
      c.fillStyle = color;
      c.fill();
      c.strokeStyle = colors.ink;
      c.lineWidth = 1.2;
      c.stroke();
    }
    c.restore();
    c.beginPath();
    c.arc(cx, cy, radius, 0, 7);
    c.strokeStyle = colors.muted;
    c.lineWidth = 2;
    c.stroke();
    label(c, cx, cy + radius + 15, "The smallest gap", { light: true, align: "center", color: colors.muted });
  }

  function drawCurve() {
    plot.clear();
    const [low, high] = [-4.2, -0.6];
    axes = new Plot(plot, { x: SPEEDS, y: [low, high], log: true, box: [56, 40, -16, -38] });
    // The bands follow the gap divided by the roughness: 1 and 3 are their borders.
    const border = (ratio) => {
      const i = curve.findIndex((p) => p[2] >= ratio);
      if (i <= 0) return i === 0 ? SPEEDS[0] : SPEEDS[1];
      const [a, b] = [curve[i - 1], curve[i]];
      return a[0] * (b[0] / a[0]) ** ((ratio - a[2]) / (b[2] - a[2]));
    };
    const ends = [SPEEDS[0], border(1), border(3), SPEEDS[1]];
    BANDS.forEach(([name, color], i) => {
      axes.bar(ends[i], ends[i + 1], low, high, fade(colors[color], 0.1));
      const wide = axes.px(ends[i + 1]) - axes.px(ends[i]);
      if (wide > 62) axes.label((axes.px(ends[i]) + axes.px(ends[i + 1])) / 2, axes.top + 16, name, { align: "center", light: true, color: colors.muted });
    });
    axes.axes({
      x: "Speed in m/s", y: "Friction coefficient",
      xs: [0.0001, 0.001, 0.01, 0.1, 1, 10], formatX: String, ys: [-4, -3, -2, -1], formatY: (v) => String(10 ** v),
    });
    axes.clip(() => {
      axes.line(curve.map((p) => [p[0], Math.log10(p[1])]), colors.s3, 2.5);
      const here = [speedOf(speed.value), Math.log10(Math.max(state.friction, 1e-9))];
      axes.stroke([[axes.px(here[0]), axes.top], [axes.px(here[0]), axes.bottom]], fade(colors.muted, 0.7), 1, [4, 4]);
      axes.dot(here, 7, colors.s2);
    });
  }

  draggable(plot, () => axes ? [axes.handle([speedOf(speed.value), Math.log10(state.friction)], (v) => {
    speed.value = Math.log10(Math.min(SPEEDS[1], Math.max(SPEEDS[0], v)));
    change();
  }, 60)] : []);

  change();
  read();
  return {
    redraw() {
      drawPad();
      drawCurve();
    },
    frame(dt) {
      pad.step(HURRY * dt);
      way += dt * 60 * speedOf(speed.value) ** 0.4;
      read();
      drawPad();
      drawCurve();
    },
  };
}
