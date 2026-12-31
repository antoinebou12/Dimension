// A shaft that turns in oil: where it swims, the pressure around it, and the Stribeck curve.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { table } from "../fields.js";
import { magnifier } from "../bumps.js";

/** Meters: radius and length of the bearing, the gap all around, and the roughness of both sides. */
const [RADIUS, WIDTH, GAP, ROUGH] = [0.025, 0.03, 50e-6, 1e-6];
const TAU = 2 * Math.PI;
/** The picture shows at most this many turns in a second. */
const SEEN = 0.35;
/** Places around the shaft in the picture, and the size of the map. */
const AROUND = 180;
const [ACROSS, UP] = [120, 16];
/** Turns per minute of the curve, and how many points it has. */
const SPEEDS = [1, 10_000];
const POINTS = 56;
const TRAIL = 700;
const BANDS = [["Boundary", "low"], ["Mixed", "s2"], ["Full film", "s1"]];
const speedOf = (v) => 10 ** v;
const loadOf = (v) => 10 ** v;
const round = (v) => Math.round(v).toLocaleString("en-US");

/** How a piston pushes a crankshaft, over two turns: once hard when the fuel burns, and its own mass all the time. */
function piston(turn) {
  const angle = TAU * turn;
  const burns = Math.exp(-(((((turn + 1) % 2) - 1.06) / 0.09) ** 2));
  return [0.22 * Math.sin(angle), -0.12 - 0.95 * burns + 0.3 * Math.cos(angle)];
}

export function mount(root, { OilBearing }) {
  const canvas = stage(root, "A shaft that turns in a hole with oil, and the pressure around it. Drag the arrow to push it.", "tall");
  legend(root, [["s2", "Pressure of the oil"], ["low", "Load"], ["s1", "Way of the middle"], ["shape", "Shaft and housing"]]);
  const say = caption(root);
  const bar = controls(root);
  const load = bar.slider("Load", { min: 2, max: 4.5, step: 0.05, value: 3.5, format: (v) => `${digits(loadOf(v) / 1000, 2)} kN` }, change);
  const speed = bar.slider("Speed", { min: 0, max: 4, step: 0.02, value: 3, format: (v) => `${round(speedOf(v))} turns/min` }, change);
  const oil = bar.slider("Thickness of the oil", { min: 5, max: 200, step: 5, value: 50, format: (v) => `${v} mPa·s` }, change);
  const engine = bar.toggle("Push like a piston", false, change);
  const numbers = readouts(root, { regime: "Regime", gap: "Smallest gap", ratio: "Gap / roughness", peak: "Highest pressure", bumps: "Carried by bumps", friction: "Friction coefficient" });
  const [one, other] = [h("div", {}, h("h3", {}, "The film, cut open and laid flat")), h("div", {}, h("h3", {}, "Stribeck curve"))];
  root.append(h("div", { class: "pair" }, one, other));
  const flat = new View(stage(one, "The pressure at each place of the film, from one side of the bearing to the other", "low"), { flat: true });
  const plot = new View(stage(other, "Friction against the speed, with the bearing as a dot", "low"), { flat: true });

  const view = new View(canvas, { flat: true });
  const bearing = new OilBearing(RADIUS, WIDTH, GAP);
  // A second one goes to its place for one speed after the other, a few in each picture.
  const probe = new OilBearing(RADIUS, WIDTH, GAP);
  const map = new Pixels(ACROSS, UP);
  let direction = -Math.PI / 2;
  let curve = [];
  let next = POINTS;
  let known = "";
  let turned = 0;
  let trail = [];
  let state = {};
  let place = {};
  let axes = null;

  const push = () => {
    const size = loadOf(load.value);
    if (!engine.checked) return [size * Math.cos(direction), size * Math.sin(direction)];
    // Turned, so that the piston pushes where the arrow points.
    const [x, y] = piston(turned).map((v) => v * size);
    const [c, s] = [Math.cos(direction + Math.PI / 2), Math.sin(direction + Math.PI / 2)];
    return [c * x - s * y, s * x + c * y];
  };

  function change() {
    const key = [load.value, oil.value].join();
    if (key === known) return;
    known = key;
    // It starts with the highest speed, where the film is thick.
    next = 0;
  }

  /** Turns per minute of a point of the curve. */
  const speedAt = (i) => SPEEDS[1] * (SPEEDS[0] / SPEEDS[1]) ** (i / (POINTS - 1));

  function follow() {
    for (let k = 0; k < 2 && next < POINTS; k++, next++) {
      probe.set(0, -loadOf(load.value), speedAt(next) / 60, oil.value / 1000, ROUGH);
      probe.settle();
      const [, , , ratio, , friction] = probe.state();
      curve[next] = [speedAt(next), friction, ratio];
    }
  }

  function read() {
    const [x, y, gap, ratio, bumps, friction] = bearing.state();
    const around = bearing.pressures(AROUND, 1);
    const [fx, fy] = push();
    const size = Math.hypot(fx, fy);
    state = { x, y, gap, ratio, friction, around, size, angle: Math.atan2(fy, fx), peak: Math.max(...around), regime: bearing.regime(), part: Math.min(1, bumps / size) };
    numbers.set({
      regime: state.regime, gap: `${digits(1e6 * gap, 2)} µm`, ratio: digits(ratio, 2), peak: `${digits(state.peak / 1e6, 2)} N/mm²`,
      bumps: `${(100 * state.part).toFixed(0)} %`, friction: digits(friction, 2),
    });
    say(engine.checked ? "Each time the fuel burns, the piston pushes hard. The shaft has no time to touch the wall, because it first has to press the oil out of the gap."
      : state.regime === "Full film" ? "The shaft drags oil into the narrow side, and the pressure there lifts it off the wall. It does not rest right below the load, but to the side where the gap gets narrower."
        : state.regime === "Mixed" ? "The gap is only a few times as high as the bumps. The highest ones touch already, so friction starts to rise."
          : "Too slow, or too much load. The oil gets pressed out, and metal rubs on metal. This is why an engine wears most when it starts.");
  }

  /** The gap at an angle in meters. */
  const gapAt = (angle) => GAP - state.x * Math.cos(angle) - state.y * Math.sin(angle);

  function drawBearing() {
    const c = view.context;
    view.clear();
    const { width, height } = view;
    const narrow = width < 520;
    const hole = Math.min(0.31 * width, 0.32 * height);
    const [cx, cy] = [narrow ? 0.5 * width : 0.5 * width, 0.5 * height];
    const open = 0.24 * hole;
    const shaft = hole - open;
    const shell = 1.5 * hole;
    const at = (radius, angle) => [cx + radius * Math.cos(angle), cy - radius * Math.sin(angle)];
    const [mx, my] = [cx + (open * state.x) / GAP, cy - (open * state.y) / GAP];
    const steel = mix(colors.shape, colors.stage, 0.1);

    // The housing, with light from above.
    const light = c.createLinearGradient(0, cy - shell, 0, cy + shell);
    light.addColorStop(0, mix(colors.shape, colors.stage, 0.45));
    light.addColorStop(1, mix(colors.shape, colors.ink, 0.12));
    c.beginPath();
    c.arc(cx, cy, shell, 0, TAU);
    c.arc(cx, cy, hole, 0, TAU, true);
    c.fillStyle = light;
    c.fill("evenodd");
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.5;
    for (const r of [shell, hole]) {
      c.beginPath();
      c.arc(cx, cy, r, 0, TAU);
      c.stroke();
    }

    // The oil, with its pressure as the color.
    const most = Math.max(state.peak, 1);
    const step = TAU / AROUND;
    for (let i = 0; i < AROUND; i++) {
      const [from, to] = [(i - 0.52) * step, (i + 0.52) * step];
      c.beginPath();
      c.moveTo(...at(hole, from));
      c.lineTo(...at(hole, to));
      c.lineTo(mx + shaft * Math.cos(to), my - shaft * Math.sin(to));
      c.lineTo(mx + shaft * Math.cos(from), my - shaft * Math.sin(from));
      c.fillStyle = mix(mix(colors.stage, colors.s2, 0.16), colors.low, Math.min(1, state.around[i] / most) ** 0.8);
      c.fill();
    }

    // The pressure as a hill around the hole. It is as high as one N/mm² or more, but it always fits.
    const high = Math.min(shell - hole - 6, ((shell - hole) * state.peak) / 6e6);
    if (high > 1) {
      const rim = (i) => at(hole + 3 + (high * state.around[(i + AROUND) % AROUND]) / most, i * step);
      c.beginPath();
      for (let i = 0; i <= AROUND; i++) c.lineTo(...rim(i));
      for (let i = AROUND; i >= 0; i--) c.lineTo(...at(hole + 1, i * step));
      c.closePath();
      c.fillStyle = fade(colors.s2, 0.45);
      c.fill();
      c.strokeStyle = colors.s2;
      c.lineWidth = 1.4;
      c.beginPath();
      for (let i = 0; i < AROUND; i += 4) {
        if (state.around[i] < 0.06 * most) continue;
        const [x, y] = rim(i);
        const [u, v] = at(hole + 1, i * step);
        c.moveTo(x, y);
        c.lineTo(u, v);
        for (const side of [0.35, -0.35]) {
          const [p, q] = [Math.cos(i * step + side), -Math.sin(i * step + side)];
          c.moveTo(u, v);
          c.lineTo(u + 5 * p, v + 5 * q);
        }
      }
      c.stroke();
      c.lineWidth = 2.5;
      c.beginPath();
      for (let i = 0; i <= AROUND; i++) c.lineTo(...rim(i));
      c.stroke();
    }

    // The shaft, with a mark that shows how it turns.
    const shine = c.createRadialGradient(mx - 0.35 * shaft, my - 0.45 * shaft, 0.05 * shaft, mx, my, shaft);
    shine.addColorStop(0, mix(steel, colors.stage, 0.5));
    shine.addColorStop(1, mix(steel, colors.ink, 0.1));
    c.beginPath();
    c.arc(mx, my, shaft, 0, TAU);
    c.fillStyle = shine;
    c.fill();
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.5;
    c.stroke();
    const spun = TAU * turned;
    c.strokeStyle = fade(colors.ink, 0.35);
    c.lineWidth = 2;
    for (let k = 0; k < 6; k++) {
      const angle = spun + (k * TAU) / 6;
      c.beginPath();
      c.moveTo(mx + 0.84 * shaft * Math.cos(angle), my - 0.84 * shaft * Math.sin(angle));
      c.lineTo(mx + 0.97 * shaft * Math.cos(angle), my - 0.97 * shaft * Math.sin(angle));
      c.stroke();
    }
    c.save();
    c.translate(mx, my);
    c.rotate(-spun);
    c.fillStyle = fade(colors.ink, 0.35);
    c.fillRect(0.72 * shaft, -0.06 * shaft, 0.28 * shaft, 0.12 * shaft);
    c.restore();
    // It turns to the left.
    c.beginPath();
    c.arc(mx, my, 0.6 * shaft, -0.75 * Math.PI, -0.25 * Math.PI);
    c.strokeStyle = colors.ink;
    c.lineWidth = 2.5;
    c.stroke();
    const tip = [mx - 0.6 * shaft * Math.SQRT1_2, my - 0.6 * shaft * Math.SQRT1_2];
    c.beginPath();
    c.moveTo(tip[0] - 5, tip[1] + 6);
    c.lineTo(tip[0] + 8, tip[1] + 2);
    c.lineTo(tip[0] - 2, tip[1] - 9);
    c.fillStyle = colors.ink;
    c.fill();

    // Where the bumps touch.
    c.lineCap = "round";
    for (let i = 0; i < AROUND; i++) {
      const ratio = gapAt(i * step) / ROUGH;
      if (ratio > 3) continue;
      c.beginPath();
      c.moveTo(...at(hole, (i - 0.5) * step));
      c.lineTo(...at(hole, (i + 0.5) * step));
      c.strokeStyle = fade(colors.low, Math.min(1, 1.4 - ratio / 3));
      c.lineWidth = 7;
      c.stroke();
    }

    // The way of the middle, which is the reason for the large gap in the picture.
    c.beginPath();
    trail.forEach(([x, y]) => c.lineTo(cx + (open * x) / GAP, cy - (open * y) / GAP));
    c.strokeStyle = colors.s1;
    c.lineWidth = 2;
    c.stroke();
    c.strokeStyle = colors.ink;
    c.lineWidth = 1.5;
    c.beginPath();
    c.moveTo(cx - 6, cy);
    c.lineTo(cx + 6, cy);
    c.moveTo(cx, cy - 6);
    c.lineTo(cx, cy + 6);
    c.stroke();
    c.beginPath();
    c.arc(mx, my, 5, 0, TAU);
    c.fillStyle = colors.s1;
    c.fill();
    c.strokeStyle = colors.stage;
    c.stroke();

    // The load. Its length follows the slider, which counts in powers of ten.
    const long = shaft * (0.3 + 0.26 * (load.value - 2)) * (engine.checked ? state.size / loadOf(load.value) : 1);
    const [ux, uy] = [Math.cos(state.angle), -Math.sin(state.angle)];
    const end = [mx + long * ux, my + long * uy];
    c.strokeStyle = colors.low;
    c.lineWidth = 5;
    c.beginPath();
    c.moveTo(mx + 8 * ux, my + 8 * uy);
    c.lineTo(end[0] - 8 * ux, end[1] - 8 * uy);
    c.stroke();
    c.beginPath();
    c.moveTo(...end);
    c.lineTo(end[0] - 15 * ux + 8 * uy, end[1] - 15 * uy - 8 * ux);
    c.lineTo(end[0] - 15 * ux - 8 * uy, end[1] - 15 * uy + 8 * ux);
    c.fillStyle = colors.low;
    c.fill();
    label(c, end[0] + 12, end[1] + 4, `${digits(state.size / 1000, 2)} kN`, { color: colors.low });
    place = { mx, my, shaft, end };

    const [lens, edge] = narrow ? [34, 44] : [54, 74];
    magnifier(c, [edge, edge - 6], lens, state.ratio, 60 * turned * 6, narrow ? "" : "The smallest gap");
    const turns = speedOf(speed.value) / 60;
    if (turns > SEEN) label(c, width - 12, height - 12, `${round(turns / SEEN)} times slower than real`, { light: true, color: colors.muted, align: "right" });
    label(c, 12, height - 12, narrow ? "Gap 100 times larger" : "The gap is drawn about 100 times larger than it is", { light: true, color: colors.muted });
  }

  function drawMap() {
    flat.clear();
    const box = [44, 12, -20, -36];
    const field = new Plot(flat, { x: [0, 360], y: [0, 1000 * WIDTH], box });
    const values = bearing.pressures(ACROSS, UP);
    const bytes = table(mix(colors.stage, colors.s2, 0.16), colors.low);
    map.paint((i) => {
      const at = 3 * Math.round(255 * Math.min(1, values[i] / Math.max(state.peak, 1)) ** 0.8);
      return bytes.slice(at, at + 3);
    });
    const c = flat.context;
    map.draw(c, field.left, field.top, field.right - field.left, field.bottom - field.top, { smooth: true });
    field.axes({ x: "Angle around the shaft, from the right side", xs: [0, 90, 180, 270, 360], ys: [0, 10, 20, 30], formatX: (v) => `${v}°`, formatY: (v) => `${v}`, grid: false });
    const down = (((state.angle * 180) / Math.PI) % 360 + 360) % 360;
    field.stroke([[field.px(down), field.top], [field.px(down), field.bottom]], colors.ink, 1.5, [4, 4]);
    field.label(field.px(down) + (down > 300 ? -6 : 6), field.top + 16, "load", { align: down > 300 ? "right" : "left" });
  }

  function drawCurve() {
    plot.clear();
    const [low, high] = [-3.4, -0.5];
    axes = new Plot(plot, { x: SPEEDS, y: [low, high], log: true, box: [50, 26, -26, -36] });
    const points = curve.filter(Boolean).slice().sort((a, b) => a[0] - b[0]);
    const border = (ratio) => {
      const i = points.findIndex((p) => p[2] >= ratio);
      if (i <= 0) return i === 0 ? SPEEDS[0] : SPEEDS[1];
      const [a, b] = [points[i - 1], points[i]];
      return a[0] * (b[0] / a[0]) ** ((ratio - a[2]) / (b[2] - a[2]));
    };
    const ends = [SPEEDS[0], border(1), border(3), SPEEDS[1]];
    BANDS.forEach(([name, color], i) => {
      axes.bar(ends[i], ends[i + 1], low, high, fade(colors[color], 0.1));
      if (axes.px(ends[i + 1]) - axes.px(ends[i]) > 58) axes.label((axes.px(ends[i]) + axes.px(ends[i + 1])) / 2, axes.top + 15, name, { align: "center", light: true, color: colors.muted });
    });
    axes.axes({ x: "Turns per minute", y: "Friction coefficient", xs: [1, 10, 100, 1000, 10000], formatX: round, ys: [-3, -2, -1], formatY: (v) => String(10 ** v) });
    axes.clip(() => {
      axes.line(points.map((p) => [p[0], Math.log10(p[1])]), colors.s3, 2.5);
      if (engine.checked) return;
      axes.dot([speedOf(speed.value), Math.log10(state.friction)], 7, colors.s2);
    });
  }

  draggable(view, () => (place.end ? [{
    pixel: place.end,
    reach: 60,
    move(_, e) {
      const box = canvas.getBoundingClientRect();
      const [x, y] = [e.clientX - box.left - place.mx, place.my - (e.clientY - box.top)];
      const long = Math.hypot(x, y) / place.shaft;
      if (long > 0.1) direction = Math.atan2(y, x);
      load.value = Math.min(4.5, Math.max(2, 2 + (long - 0.3) / 0.26));
      change();
    },
  }] : []));
  draggable(plot, () => (axes ? [axes.handle([speedOf(speed.value), Math.log10(state.friction)], (v) => {
    speed.value = Math.log10(Math.min(SPEEDS[1], Math.max(SPEEDS[0], v)));
    change();
  }, 60)] : []));

  const give = () => bearing.set(...push(), speedOf(speed.value) / 60, oil.value / 1000, ROUGH);
  change();
  give();
  bearing.settle();
  read();
  return {
    redraw() {
      drawBearing();
      drawMap();
      drawCurve();
    },
    frame(dt) {
      const turns = speedOf(speed.value) / 60;
      const time = dt * Math.min(1, SEEN / turns);
      turned = (turned + time * turns) % 1000;
      give();
      bearing.step(time);
      read();
      follow();
      trail.push([state.x, state.y]);
      if (trail.length > TRAIL) trail = trail.slice(-TRAIL);
      drawBearing();
      drawMap();
      drawCurve();
    },
  };
}
