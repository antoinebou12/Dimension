// A wheel and a sliding block start together. The wheel rolls, slips or stands still.

import { groups } from "../fields.js";
import { sheet } from "../flat.js";
import { axisAngle, multiply, rotate } from "../math.js";
import { Plot } from "../plot.js";
import { Solids, solid } from "../solids.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { View, colors, mix } from "../view.js";

/** Length of the track in meters, and where the wheel and the block are across it. */
const LENGTH = 7;
const WHEEL = -0.6;
const BLOCK = 0.65;
const SIZE = [0.35, 0.25, 0.3];
/** Meters on the picture for one newton of friction, for bodies of 1 kg. */
const NEWTON = 0.22;
/** Degrees per second while the track tilts by itself. */
const TILTING = 1.5;

/** What each button sets: shape, angle, b / R, grip and first speed. */
const TRIPS = {
  flat: [0, 0.05, 0.4, 2],
  slide: [0, 0, 0.15, 3.5],
  tilt: [0, 0.04, 0.4, 0],
  slope: [10, 0.02, 0.4, 0],
  steep: [35, 0.02, 0.15, 0],
};
const PARTS = { ball: ["solid ball", "5/7"], cylinder: ["solid cylinder", "2/3"], ring: ["ring", "1/2"] };

const signed = (v) => (Math.abs(v) < 0.005 ? 0 : v).toFixed(2).replace("-", "−");

/** Turns a closed or open line of [radius, z] around the z axis. Every second piece gets the other color. */
function lathe(line, parts, pieces = 48) {
  const points = [];
  const index = line.map(([r, z]) => {
    const start = points.length;
    if (r === 0) {
      points.push([0, 0, z]);
      return () => start;
    }
    for (let i = 0; i < pieces; i++) points.push([r * Math.cos((2 * Math.PI * i) / pieces), r * Math.sin((2 * Math.PI * i) / pieces), z]);
    return (i) => start + (i % pieces);
  });
  const triangles = [];
  for (let k = 0; k + 1 < line.length; k++) {
    for (let i = 0; i < pieces; i++) {
      const [a, b, c, d] = [index[k](i), index[k](i + 1), index[k + 1](i + 1), index[k + 1](i)];
      if (a !== b) triangles.push(a, b, c);
      if (c !== d) triangles.push(a, c, d);
    }
  }
  const sector = (t) => {
    const [x, y] = [0, 1].map((k) => t[0][k] + t[1][k] + t[2][k]);
    return Math.floor((Math.atan2(y, x) / (2 * Math.PI) + 1) * parts) % 2 === 1;
  };
  return solid(points, triangles, sector);
}

function box([x, y, z]) {
  const points = Array.from({ length: 8 }, (_, i) => [i & 1 ? x : -x, i & 2 ? y : -y, i & 4 ? z : -z]);
  const faces = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
  return solid(points, faces.flatMap(([a, b, c, d]) => [a, b, c, a, c, d]));
}

function wheels(radius) {
  const arc = Array.from({ length: 25 }, (_, i) => (Math.PI * i) / 24 - Math.PI / 2);
  const [wide, inner] = [0.16, 0.86 * radius];
  return {
    ball: lathe(arc.map((a, i) => [i % 24 ? radius * Math.cos(a) : 0, radius * Math.sin(a)]), 6),
    cylinder: lathe([[0, -wide], [radius, -wide], [radius, wide], [0, wide]], 6),
    ring: lathe([[inner, -wide], [radius, -wide], [radius, wide], [inner, wide], [inner, -wide]], 6),
  };
}

export function mount(root, { RollingRace }) {
  const trip = choice(root, "Experiment", [["flat", "Flat ground"], ["slide", "Thrown without spin"], ["tilt", "Tilt slowly"], ["slope", "Down a slope"], ["steep", "Steep and slippery"]], "flat", load);
  const canvas = stage(root, "A wheel and a sliding block on a track in 3D, with the way of a dot on the rim");
  const view = new View(canvas, { target: [0, 0, 0], fit: [4.4, 1.6], yaw: 0.08, pitch: 0.36 });
  const solids = new Solids(view);
  const chart = sheet(root, "Speed of the wheel, of its rim and of the block over time", "low");
  chart.canvas.style.marginTop = "0.75rem";
  legend(root, [["s1", "Wheel"], ["s3", "Its rim, and the way of a dot on it"], ["s2", "Block"], ["ink", "Friction"]]);
  const say = caption(root);

  const row = controls(root);
  const shape = row.select("Shape", [["ball", "Solid ball"], ["cylinder", "Solid cylinder"], ["ring", "Ring"]], "ball", () => start());
  const by = () => {
    tilting = false;
    start();
  };
  const angle = row.slider("Slope", { min: 0, max: 45, step: 0.5, value: 0, format: (v) => `${v.toFixed(1)}°` }, by);
  const resistance = row.slider("Rolling coefficient b/R", { min: 0, max: 0.1, step: 0.005, value: 0.05, format: (v) => v.toFixed(3) }, by);
  const grip = row.slider("Grip μ", { min: 0, max: 1, step: 0.05, value: 0.4, format: (v) => v.toFixed(2) }, by);
  const speed = row.slider("First speed", { min: 0, max: 4, step: 0.1, value: 2, format: (v) => `${v.toFixed(1)} m/s` }, by);
  const rolls = row.toggle("Starts with spin", true, () => start());
  row.button("Start again", () => (TRIPS[trip.value] && trip.value === "tilt" ? load("tilt") : start()));

  const out = readouts(root, {
    state: "The wheel",
    speed: "Speed of the wheel",
    rim: "Speed of its rim",
    wheel: "Way of the wheel",
    block: "Way of the block",
    heat: "Energy of the wheel that became heat",
  });

  let race = null;
  let state = {};
  let formulas = [];
  let tilting = false;
  let turning = 0;
  let done = false;
  let dirty = true;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const first = new RollingRace("ball", 0, 0, 0, 0, true);
  const { radius } = first;
  first.free();
  const shapes = wheels(radius);
  const [slab, mark, block] = [box([LENGTH / 2 + 0.6, 0.06, 1.15]), box([0.012, 0.004, 1.15]), box(SIZE)];

  function load(name) {
    [angle.value, resistance.value, grip.value, speed.value] = TRIPS[name];
    rolls.checked = name !== "slide";
    tilting = name === "tilt";
    turning = 0;
    start();
  }

  function start() {
    race?.free();
    race = new RollingRace(shape.value, angle.value, resistance.value, grip.value, speed.value, rolls.checked);
    formulas = Array.from(race.formulas());
    // A steep track needs more room.
    view.fit[1] = Math.max(1.5, 1.2 + 0.52 * LENGTH * Math.sin((angle.value * Math.PI) / 180));
    view.resize();
    done = false;
    read();
    if (calm && !tilting) while (!done) advance(0.1);
  }

  function read() {
    const [time, place, turned, wheelSpeed, rim, friction, blockPlace, blockSpeed, blockFriction] = race.state();
    state = { time, place, turned, wheelSpeed, rim, friction, blockPlace, blockSpeed, blockFriction, does: time > 0 ? race.does() : "" };
    dirty = true;
  }

  function advance(seconds) {
    race.advance(seconds);
    read();
    if (tilting) {
      if (state.does !== "rests") {
        tilting = false;
        return;
      }
      if (angle.value >= 45) tilting = false;
      turning = Math.min(45, turning + TILTING * seconds);
      if (turning - angle.value >= 1) {
        angle.value = Math.floor(turning);
        start();
      }
      return;
    }
    const still = state.does === "rests" || state.place > LENGTH + 0.6;
    done = (still && (state.blockSpeed === 0 || state.blockPlace > LENGTH + 0.6)) || state.time >= 60;
  }

  function drawScene() {
    view.clear();
    const tilt = (angle.value * Math.PI) / 180;
    const turn = axisAngle([0, 0, 1], -tilt);
    const at = (along, above, across) => rotate(turn, [along - LENGTH / 2, above, across]);
    const items = [{ mesh: slab, place: at(LENGTH / 2, -0.06, 0), turn, color: mix(colors.shape, colors.stage, 0.25) }];
    const line = mix(colors.shape, colors.ink, 0.35);
    for (let i = 0; i <= LENGTH; i++) items.push({ mesh: mark, place: at(i, 0.002, 0), turn, color: line });
    const [wheelHere, blockHere] = [state.place, state.blockPlace].map((v) => v < LENGTH + 0.55 && v > -0.6);
    if (wheelHere) {
      items.push({
        mesh: shapes[shape.value], place: at(state.place, radius, WHEEL), color: colors.s1, core: mix(colors.s1, "#ffffff", 0.6),
        turn: multiply(turn, axisAngle([0, 0, 1], -state.turned)),
      });
    }
    if (blockHere) items.push({ mesh: block, place: at(state.blockPlace, SIZE[1], BLOCK), turn, color: colors.s2 });
    solids.draw(items);
    for (let i = 0; i <= LENGTH; i += view.scale > 60 ? 1 : 2) view.text(at(i, 0, 1.15), i ? `${i} m` : "0", { dx: 0, dy: 17, align: "center", color: colors.muted });

    // The way of a dot on the rim, in the plane of the front side.
    const front = shape.value === "ball" ? WHEEL : WHEEL + 0.17;
    const dot = race.dot();
    const every = Math.max(1, Math.floor(dot.length / 1600));
    const way = [];
    for (let i = 0; i < dot.length; i += 2 * every) if (dot[i] < LENGTH + 0.5) way.push(view.project(at(dot[i], dot[i + 1], front)));
    view.push(500, (c) => {
      c.beginPath();
      way.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
      c.strokeStyle = colors.s3;
      c.lineWidth = 2;
      c.lineJoin = "round";
      c.stroke();
    });
    if (wheelHere) view.dot(at(state.place - radius * Math.sin(state.turned), radius * (1 - Math.cos(state.turned)), front), 5, colors.s3, { lift: 600 });

    const arrow = (along, across, friction) => {
      if (Math.abs(friction) * NEWTON < 0.03) return;
      const foot = at(along, 0.03, across);
      const tip = at(along + friction * NEWTON, 0.03, across);
      view.arrow(foot, tip.map((v, k) => v - foot[k]), colors.ink, 3, 700);
    };
    // They start at the end of the body, where nothing hides them.
    if (wheelHere) arrow(state.place + 1.1 * radius * Math.sign(state.friction), WHEEL, state.friction);
    if (blockHere) arrow(state.blockPlace + SIZE[0] * Math.sign(state.blockFriction), BLOCK, state.blockFriction);
    view.flush();
  }

  function drawChart() {
    chart.clear();
    const rows = groups(race.speeds(), 4);
    const every = Math.max(1, Math.floor(rows.length / 400));
    const some = rows.filter((_, i) => i % every === 0 || i === rows.length - 1);
    const values = some.flatMap((r) => r.slice(1));
    const [low, high] = [Math.min(0, ...values), Math.max(0.5, ...values)];
    const plot = new Plot(chart, { x: [0, Math.max(1.5, state.time)], y: [low, 1.12 * high], box: [44, 26, -14, -38] });
    plot.axes({ x: "Time in seconds", y: "Speed in m/s" });
    if (!rolls.checked && angle.value === 0 && speed.value > 0) {
      plot.line([[0, formulas[4]], [Math.max(1.5, state.time), formulas[4]]], colors.muted, 1, [4, 4]);
      plot.label(plot.right - 4, plot.py(formulas[4]) - 7, `${PARTS[shape.value][1]} of the first speed`, { align: "right", light: true, color: colors.muted });
    }
    const curve = (k, color, width, dash) => plot.line(some.map((r) => [r[0], r[k]]), color, width, dash);
    // Wide, because the wheel is sometimes exactly as fast.
    curve(3, colors.s2, 5);
    curve(1, colors.s1, 2.5);
    curve(2, colors.s3, 2, [4, 9]);
  }

  function words() {
    const [rest, slip, wheelStops, blockStops, rolling] = formulas;
    const [name, part] = PARTS[shape.value];
    const lost = state.place > LENGTH + 0.55 ? " It has left the track." : "";
    if (tilting) return `The track gets steeper. The wheel stands still until the slope is ${rest.toFixed(1)}°, where the tangent of the angle is b/R.`;
    if (angle.value === 0) {
      if (!rolls.checked) {
        const now = state.does === "rolls" ? "It rolls now, and friction does no more work." : state.does === "slips" ? "Friction makes the wheel slower and its rim faster." : "";
        return `${now} A ${name} begins to roll at ${part} of its first speed, here at ${rolling.toFixed(2)} m/s.${lost}`.trim();
      }
      const wheelText = resistance.value === 0 ? "The wheel would never stop, because nothing slows it down" : `By the formulas, the wheel stops after ${digits(wheelStops, 3)} m`;
      return `${wheelText}, and the block ${grip.value === 0 ? "does not stop either" : `after ${digits(blockStops, 3)} m`}.${lost}`;
    }
    const limits = `On this ground, the ${name} stands still below ${rest.toFixed(1)}° and slips above ${slip.toFixed(1)}°.`;
    const block = state.blockPlace === 0 ? " Friction holds the block."
      : state.does === "slips" && speed.value === 0 ? " Now it slips, and then it is only as fast as the block." : "";
    return `${limits}${block}${lost}`;
  }

  function draw() {
    drawScene();
    drawChart();
    out.set({
      state: { rests: "stands still", rolls: "rolls", slips: "slips" }[state.does] ?? "is ready",
      speed: `${signed(state.wheelSpeed)} m/s`,
      rim: `${signed(state.rim)} m/s`,
      wheel: `${signed(state.place)} m`,
      block: `${signed(state.blockPlace)} m`,
      heat: `${(100 * race.heat()).toFixed(1)} %`,
    });
    say(words());
    dirty = false;
  }

  load("flat");
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!done) advance(dt);
      if (dirty || view.dirty || chart.dirty) {
        view.dirty = chart.dirty = false;
        draw();
      }
    },
  };
}
