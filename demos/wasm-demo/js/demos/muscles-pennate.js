// Two muscles with the same amount of flesh: one with long fibers, and one with slanted short ones.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { Plot } from "../plot.js";
import { flesh, tendon } from "../muscle-arm.js";
import { iconButton } from "../icons.js";

/** Volume in cubic meters, and length and thickness in meters of both muscles at rest. */
const [VOLUME, LONG, THICK] = [1.5e-4, 0.2, 0.04];
const G = 9.81;
const FASTEST = 10;
const PLACES = [-0.075, 0.075];
/** Seconds of pulling, and of the whole exercise. */
const [PULL, ROUND] = [1.3, 2.6];
const names = ["Straight fibers", "Slanted fibers"];
const cm = (v) => `${(100 * v).toFixed(1)} cm`;

export function mount(root, { MusclePennate, muscleCurves }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "Two muscles that hang from a bar and lift the same weight. The fibers of the right one run at an angle between two sheets of tendon.", "tall"), { flat: true, target: [0, -0.14, 0], fit: [0.155, 0.185] });
  legend(left, [["bad", "Fibers, darker when they pull"], ["s1", "Weight"]]);
  const say = caption(left);
  const bar = controls(right);
  const angle = bar.slider("Angle of the fibers", { min: 12, max: 40, value: 25, format: (v) => `${v}°` }, () => build());
  const weight = bar.slider("Weight", { min: 1, max: 60, value: 10, format: (v) => `${v} kg` });
  iconButton(bar, "exercise", "Pull and rest", () => {
    playing = true;
    clock = 0;
  });
  const signal = bar.slider("Signal", { min: 0, max: 100, step: 5, value: 100, format: percentOf }, () => (playing = false));
  const plotted = new View(stage(right, "The largest force of both muscles for each speed of the weight", "small"), { flat: true });
  legend(right, [["s2", names[0]], ["s1", names[1]]]);
  const numbers = readouts(right, { straight: "Can hold, straight", slanted: "Can hold, slanted", up: "Lifts by, straight", up2: "Lifts by, slanted" });

  let muscles = [];
  let rests = [];
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let clock = 0;

  function percentOf(v) {
    return `${v} %`;
  }
  function build() {
    muscles = [0, angle.value].map((degrees) => new MusclePennate(VOLUME, LONG, THICK, degrees));
    rests = muscles.map((m) => read(m).whole);
    clock = 0;
  }
  function read(muscle) {
    const [sheet, thick, fiber, whole, turn, length, speed, active, strongest] = muscle.state();
    return { sheet, thick, fiber, whole, turn, length, speed, active, strongest };
  }

  /** A bundle of fibers as a band whose middle is thicker. It keeps its area. */
  function bundle(from, to, wide, color) {
    const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    const long = Math.hypot(dx, dy);
    const [nx, ny] = [-dy / long, dx / long];
    const edge = (sign) => Array.from({ length: 13 }, (_, i) => {
      const t = i / 12;
      const w = sign * wide * (0.32 + 0.24 * Math.sin(Math.PI * t) ** 0.6);
      return view.project([from[0] + dx * t + nx * w, from[1] + dy * t + ny * w, 0]);
    });
    const [one, two] = [edge(1), edge(-1).reverse()];
    const middle = [from, to].map((p) => view.project([...p, 0]));
    view.push(1, (c) => {
      c.beginPath();
      [...one, ...two].forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
      c.closePath();
      c.fillStyle = color;
      c.fill();
      c.strokeStyle = mix(color, "#000000", 0.3);
      c.lineWidth = 1;
      c.stroke();
      // Light on the round side.
      c.beginPath();
      c.moveTo(middle[0][0] - 1, middle[0][1] - 1);
      c.lineTo(middle[1][0] - 1, middle[1][1] - 1);
      c.strokeStyle = fade("#ffffff", 0.35);
      c.lineWidth = 1.5;
      c.stroke();
    });
  }

  /** A sheet of tendon or a cord. */
  function cord(points, wide) {
    const pixels = points.map((p) => view.project([...p, 0]));
    for (const [color, width] of [[mix(tendon(), "#000000", 0.35), wide], [tendon(), wide - 2]]) {
      view.push(2, (c) => {
        c.beginPath();
        pixels.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
        c.strokeStyle = color;
        c.lineWidth = width;
        c.lineCap = c.lineJoin = "round";
        c.stroke();
      });
    }
  }

  function drawMuscle(muscle, k) {
    const m = read(muscle);
    const x = PLACES[k];
    const top = -0.022;
    const color = flesh(m.active);
    // How wide the muscle is from the front, if it is as deep as thick at rest.
    const deep = VOLUME / (m.thick ? m.sheet * m.thick : LONG * 0.036);
    let end;
    if (m.thick) {
      const count = Math.max(6, Math.round(m.sheet / 0.0095));
      const along = m.fiber * Math.cos(m.turn);
      const [a, b] = [x - m.thick / 2, x + m.thick / 2];
      for (let i = 0; i < count; i++) {
        const y = top - 0.008 - ((i + 0.5) / count) * m.sheet;
        bundle([a, y], [b, y - along], (m.sheet / count) * Math.sin(m.turn), color);
      }
      end = top - 0.016 - m.sheet - along;
      cord([[x, top + 0.012], [a, top - 0.006], [a, top - 0.008 - m.sheet]], 5);
      cord([[b, top - 0.008 - along], [b, end + 0.006], [x, end - 0.014]], 5);
      if (m.sheet > 0.05) arc(a, top - 0.008 - 0.35 * m.sheet, m.turn);
    } else {
      // All fibers side by side. When they get shorter, they get thicker.
      const wide = VOLUME / (m.fiber * deep);
      const count = 4;
      end = top - 0.016 - m.fiber;
      for (let i = 0; i < count; i++) {
        const off = ((i + 0.5) / count - 0.5) * wide;
        bundle([x + 0.55 * off, top - 0.008], [x + 0.55 * off, top - 0.008 - m.fiber], wide / count + 0.45 * wide / count, color);
      }
      cord([[x, top + 0.012], [x, top - 0.012]], 7);
      cord([[x, end + 0.004], [x, end - 0.014]], 7);
    }
    block(x, end - 0.014, end - 0.014 - (rests[k] - m.whole));
    view.text([x, 0.004, 0], names[k], { dx: 0, dy: -14, align: "center", color: colors[k ? "s1" : "s2"] });
    return m;
  }

  /** An iron weight with its handle at this place, and the floor below it. */
  function block(x, y, floor) {
    const size = 0.022 + 0.0085 * Math.cbrt(weight.value);
    const [px, py, , one] = view.project([x, y, 0]);
    const [wide, high] = [size * one, 0.92 * size * one];
    const ground = view.project([x, floor - 0.92 * size - 0.006, 0])[1];
    view.push(3, (c) => {
      c.fillStyle = colors.shape;
      c.fillRect(px - 1.15 * wide, ground, 2.3 * wide, 4);
      const light = c.createLinearGradient(px - wide, 0, px + wide, 0);
      light.addColorStop(0, mix(colors.s1, "#000000", 0.22));
      light.addColorStop(0.35, mix(colors.s1, "#ffffff", 0.18));
      light.addColorStop(1, mix(colors.s1, "#000000", 0.35));
      c.beginPath();
      c.arc(px, py + 4, 7, 0, 7);
      c.strokeStyle = mix(colors.s1, "#000000", 0.2);
      c.lineWidth = 4;
      c.stroke();
      c.beginPath();
      c.moveTo(px - 0.62 * wide, py + 9);
      c.lineTo(px + 0.62 * wide, py + 9);
      c.lineTo(px + 0.85 * wide, py + 6 + high);
      c.lineTo(px - 0.85 * wide, py + 6 + high);
      c.closePath();
      c.fillStyle = light;
      c.fill();
      c.font = "600 13px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillStyle = "#ffffff";
      c.fillText(`${weight.value} kg`, px, py + 14 + 0.55 * high);
    });
  }

  /** The angle between the fibers and the pull. */
  function arc(x, y, turn) {
    const [px, py] = view.project([x, y, 0]);
    view.push(4, (c) => {
      c.beginPath();
      c.arc(px, py, 34, Math.PI / 2 - turn, Math.PI / 2);
      c.strokeStyle = colors.ink;
      c.lineWidth = 2;
      c.stroke();
    });
    view.text([x, y, 0], `${Math.round((turn * 180) / Math.PI)}°`, { dx: -8, dy: 40, align: "right" });
  }

  function draw() {
    view.clear();
    const [x0, y0] = view.project([-0.14, 0, 0]);
    const [x1, y1] = view.project([0.14, -0.012, 0]);
    view.push(0, (c) => {
      c.fillStyle = colors.shape;
      c.fillRect(x0, y0, x1 - x0, y1 - y0);
    });
    const states = muscles.map(drawMuscle);
    view.flush();

    plotted.clear();
    const high = Math.ceil(states[1].strongest / G / 20) * 20;
    const plot = new Plot(plotted, { x: [0, 2.1], y: [0, Math.max(40, high)], box: [40, 26, -14, -36] });
    plot.axes({ x: "Speed of the weight in m/s", y: "Largest weight in kg" });
    const load = weight.value;
    plot.line([[0, load], [2.1, load]], fade(colors.ink, 0.35), 1.5, [4, 4]);
    states.forEach((m, k) => {
      // The sheets move faster than the fibers get shorter, because these turn.
      const first = k ? Math.asin(Math.min(1, m.thick / (m.fiber / m.length))) : 0;
      const best = m.fiber / m.length;
      const curve = Array.from({ length: 51 }, (_, i) => [((i / 50) * FASTEST * best) / Math.cos(first), (m.strongest * muscleCurves(1, i / 50)[1]) / G]);
      const color = colors[k ? "s1" : "s2"];
      plot.clip(() => plot.line(curve, color, 2.5));
      const speed = Math.max(0, m.speed) * FASTEST * best / Math.cos(m.turn);
      plot.dot([Math.min(2.1, speed), load], 5, color);
    });

    numbers.set({ straight: `${(states[0].strongest / G).toFixed(0)} kg`, slanted: `${(states[1].strongest / G).toFixed(0)} kg`, up: cm(Math.max(0, rests[0] - states[0].whole)), up2: cm(Math.max(0, rests[1] - states[1].whole)) });
    const holds = states.map((m) => m.strongest / G > load);
    say(!holds[1] ? "Too heavy for both, although all fibers work."
      : !holds[0] ? `Too heavy for the straight fibers. The slanted ones lift it, because ${(states[1].strongest / states[0].strongest).toFixed(1)} times as much force fits into the same amount of flesh.`
        : "Both lift the weight. The straight fibers are longer, so they lift it faster and higher. The slanted ones get steeper while they pull, and their sheets keep their distance.");
  }

  build();
  draw();
  return {
    redraw: draw,
    frame(passed) {
      const dt = Math.min(passed, 1 / 30);
      if (playing) {
        clock += dt;
        signal.value = clock % ROUND < PULL ? 100 : 0;
      }
      for (const muscle of muscles) {
        // At its first length, the weight stands on the floor, and the muscle only bears what it can.
        const { length, active, strongest } = read(muscle);
        const load = G * weight.value;
        muscle.advance(signal.value / 100, length < 0.9995 ? load : Math.min(load, strongest * active), dt);
      }
      draw();
    },
  };
}
