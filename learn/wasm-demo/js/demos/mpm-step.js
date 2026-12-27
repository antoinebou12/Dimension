// One step of the material point method in four pictures, on a grid that is large enough to see.

import { BORDER, drawWalls } from "../materials.js";
import { View, colors, fade, mix } from "../view.js";
import { letters } from "../flat.js";
import { caption, controls, digits, player, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, CELL] = [10, 6, 0.1];
const [WIDTH, HEIGHT] = [COLUMNS * CELL, ROWS * CELL];
const STEPS = 12;
const TEXTS = [
  "Particles carry everything: their mass, their speed (arrows) and how much they are stretched. The grid is empty.",
  "Write. Each particle shares its mass, its momentum and its force with the nine nodes around it. The marked particle gives them these shares. Large dots are heavy nodes.",
  "Move the grid. Each node divides its momentum by its mass, which gives a speed. Then gravity pulls, and nodes at the floor stop. Here all forces meet, so nobody has to look for neighbors.",
  "Read. Each particle takes the average speed of its nine nodes, with the same shares as before, and moves. From the differences between the nodes, it knows how it gets stretched. The grid is wiped clean.",
];

export function mount(root, { MpmLab, nodeWeights }) {
  const canvas = stage(root, "Particles of jelly above a coarse grid. Click a particle to follow it.");
  canvas.style.aspectRatio = `${WIDTH + 0.12} / ${HEIGHT + 0.1}`;
  canvas.style.height = "auto";
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2 + 0.06, HEIGHT / 2 + 0.05] });
  const say = caption(root);
  const numbers = readouts(root, { place: "Marked particle, height", speed: "Its speed", mass: "Mass of the particles", nodes: "Mass on the grid" });
  let [dirty, chosen, state] = [true, 30, null];
  const steps = player(root, { label: "Part", interval: 1.6, onChange: () => ((state = null), (dirty = true)) });
  const bar = controls(root);
  const fast = bar.slider("Speed at the start", { min: 0, max: 3, step: 0.5, value: 1.5, format: (v) => `${v} m/s` }, () => ((state = null), (dirty = true)));

  /** Computes everything from the start, so that it is possible to go back. */
  function compute() {
    const lab = new MpmLab(COLUMNS, ROWS, CELL);
    const jelly = lab.addMaterial("jelly", 0.05, 0, 0);
    lab.addBall(jelly, 0.3, 0.34, 0.16, fast.value, -1);
    lab.setWorld(0, -9.81, 0.3, false);
    const time = lab.longestStep();
    const part = steps.step % 3;
    for (let i = 0; i < Math.floor(steps.step / 3); i++) {
      lab.writeGrid(time);
      lab.moveGrid(time);
      lab.readGrid(time);
    }
    const look = () => ({ places: lab.places(), speeds: lab.speeds(), nodes: lab.nodes() });
    const before = look();
    lab.writeGrid(time);
    if (part > 1) lab.moveGrid(time);
    const { nodes } = look();
    let [written, heaviest] = [0, 0];
    for (let i = 2; i < nodes.length; i += 4) {
      written += nodes[i];
      heaviest = Math.max(heaviest, nodes[i]);
    }
    state = { part, before, nodes, mass: lab.mass, written, heaviest, stride: lab.stride, first: steps.step === 0 };
    lab.free();
  }

  canvas.addEventListener("click", (event) => {
    const [x, y] = view.unproject(event);
    const { places } = state.before;
    let best = Infinity;
    for (let i = 0; i < places.length / 2; i++) {
      const d = Math.hypot(places[2 * i] - x, places[2 * i + 1] - y);
      if (d < best) [best, chosen] = [d, i];
    }
    dirty = true;
  });

  function draw() {
    if (!state) compute();
    const { part, before, nodes, mass, written, heaviest, stride } = state;
    const { context: c } = view;
    view.clear();
    const [left, floor, , k] = view.project([0, 0, 0]);
    const spot = (x, y) => [left + x * k, floor - y * k];
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.beginPath();
    for (let i = 0; i <= COLUMNS; i++) c.rect(...spot(i * CELL, HEIGHT), 0, HEIGHT * k);
    for (let j = 0; j <= ROWS; j++) c.rect(...spot(0, j * CELL), WIDTH * k, 0);
    c.stroke();
    drawWalls(view, WIDTH, HEIGHT, [0, 0], 0.012);

    const { places, speeds } = before;
    const color = colors.s3;
    const quiet = part > 0;
    for (let i = 0; i < places.length / 2; i++) {
      const at = spot(places[2 * i], places[2 * i + 1]);
      c.beginPath();
      c.arc(...at, 0.017 * k, 0, 7);
      c.fillStyle = quiet ? mix(color, colors.stage, 0.55) : color;
      c.fill();
      if (!quiet) view.arrow([places[2 * i], places[2 * i + 1], 0], [speeds[2 * i] * 0.03, speeds[2 * i + 1] * 0.03, 0], fade(colors.ink, 0.6), 1.2);
    }
    const [px, py] = [places[2 * chosen], places[2 * chosen + 1]];
    if (quiet) {
      for (let i = 0; i < nodes.length / 4; i++) {
        const own = nodes[4 * i + 2];
        if (own <= 1e-9) continue;
        const place = [((i % stride) - BORDER) * CELL, (Math.floor(i / stride) - BORDER) * CELL];
        c.beginPath();
        c.arc(...spot(...place), 0.03 * k * Math.sqrt(own / heaviest) + 1, 0, 7);
        c.fillStyle = fade(colors.s1, 0.85);
        c.fill();
        // While the grid is written, a node only knows its momentum.
        const share = part === 1 ? 1 / own : 1;
        const speed = [nodes[4 * i] * share, nodes[4 * i + 1] * share];
        view.arrow([...place, 0], [speed[0] * 0.03, speed[1] * 0.03, 0], colors.s1, 1.6);
      }
      // The nine nodes of the marked particle, with their shares.
      const at = [px / CELL, py / CELL];
      const first = at.map((x) => Math.floor(x - 0.5));
      const [wx, wy] = at.map((x, i) => nodeWeights(x - first[i]));
      for (let j = 0; j < 3; j++) {
        for (let i = 0; i < 3; i++) {
          const node = spot((first[0] + i) * CELL, (first[1] + j) * CELL);
          c.beginPath();
          c.moveTo(...spot(px, py));
          c.lineTo(...node);
          c.strokeStyle = fade(colors.s2, 0.75);
          c.lineWidth = 1 + 10 * wx[i] * wy[j];
          c.stroke();
          const percent = Math.round(100 * wx[i] * wy[j]);
          if (percent === 0) continue;
          const [text, size] = [`${percent} %`, Math.min(12, 0.3 * CELL * k)];
          c.font = `600 ${size}px system-ui, sans-serif`;
          c.lineWidth = 4;
          c.strokeStyle = colors.stage;
          c.textAlign = "center";
          c.textBaseline = "middle";
          c.strokeText(text, node[0], node[1] - 15);
          letters(c, text, node[0], node[1] - 15.7, { color: colors.ink, size });
        }
      }
    }
    c.beginPath();
    c.arc(...spot(px, py), 0.022 * k, 0, 7);
    c.fillStyle = colors.s2;
    c.fill();
    view.flush();
    const all = part === 0 && !state.first ? 3 : part;
    say(state.first ? TEXTS[0] : TEXTS[all]);
    numbers.set({
      place: `${digits(100 * py, 3)} cm`,
      speed: `${digits(Math.hypot(speeds[2 * chosen], speeds[2 * chosen + 1]), 3)} m/s`,
      mass: `${digits(mass, 3)} kg`,
      nodes: quiet ? `${digits(written, 3)} kg` : "empty",
    });
  }

  steps.setMax(3 * STEPS);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
