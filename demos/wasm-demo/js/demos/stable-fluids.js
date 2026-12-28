// A wind tunnel with an obstacle and a tank of paint, on a grid.

import { View, colors, fade, rgb } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [COLUMNS, ROWS, CELL] = [256, 112, 0.01];
const [WIDTH, HEIGHT] = [COLUMNS * CELL, ROWS * CELL];
const FRAME = 1 / 60;
const WIND = 1.5;
const RADIUS = 0.13;

/** 256 colors between three hex colors, as numbers that an image can take. */
function ramp(low, middle, high) {
  const [a, b, c] = [rgb(low), rgb(middle), rgb(high)];
  return Uint32Array.from({ length: 256 }, (_, i) => {
    const t = i / 127.5;
    const [from, to, part] = t < 1 ? [a, b, t] : [b, c, t - 1];
    const [red, green, blue] = from.map((x, k) => Math.round(x + (to[k] - x) * part));
    return (255 << 24) | (blue << 16) | (green << 8) | red;
  });
}

export function mount(root, { SmokeLab }) {
  const scene = choice(root, "Scene", [["tunnel", "Wind tunnel"], ["tank", "Paint in a tank"]], "tunnel", () => restart());
  const canvas = stage(root, "A fluid on a grid. Drag the disk or stir the fluid with the pointer.");
  canvas.style.aspectRatio = `${COLUMNS} / ${ROWS}`;
  canvas.style.height = "auto";
  const say = caption(root);
  const bar = controls(root);
  const show = bar.select("Show", [["dye", "Smoke"], ["speed", "Speed"], ["pressure", "Pressure"]], "dye", () => explain());
  const lines = bar.toggle("Lines along the flow", false);
  const rounds = bar.slider("Rounds for the pressure", { min: 1, max: 100, value: 40 });
  const beyond = bar.slider("Over-relaxation", { min: 1, max: 1.95, step: 0.05, value: 1.85 }, () => settings());
  const swirl = bar.slider("Extra swirl", { min: 0, max: 5, step: 0.5, value: 0 }, () => settings());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { cells: "Cells", time: "Computing time for a picture", rate: "Cells per second", divergence: "Largest divergence" });
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2, HEIGHT / 2] });
  const pixels = new Pixels(COLUMNS, ROWS);
  const image = new Uint32Array(pixels.image.data.buffer);
  const watch = new Stopwatch();
  let lab = null;
  let disk = null;
  let time = 0;
  let pointer = null;

  function explain() {
    const what = { dye: "The smoke moves with the air.", speed: "The speed: the darker, the faster.", pressure: "The pressure: blue is high, red is low." };
    say(`${what[show.value]} ${disk ? "Drag the disk, or stir the air." : "Stir the paint with the pointer."}`);
  }

  function settings() {
    lab.setOptions(swirl.value, beyond.value);
  }

  function restart() {
    lab?.free();
    const tunnel = scene.value === "tunnel";
    lab = new SmokeLab(COLUMNS, ROWS, CELL, tunnel ? WIND : 0);
    disk = tunnel ? { at: [0.55, HEIGHT / 2 + 0.004], goal: [0.55, HEIGHT / 2 + 0.004] } : null;
    if (tunnel) {
      lab.stripes(7);
      lab.setObstacle(...disk.at, RADIUS, 0, 0);
    } else {
      for (let i = 0; i < 8; i += 2) lab.fillDye(Math.round((i * COLUMNS) / 8), 0, Math.round(((i + 1) * COLUMNS) / 8), ROWS, 1);
    }
    time = 0;
    pointer = null;
    watch.value = 0;
    settings();
    explain();
    numbers.set({ cells: (COLUMNS * ROWS).toLocaleString("en-US") });
  }

  const place = (e) => view.unproject(e).slice(0, 2);
  canvas.addEventListener("pointerdown", (e) => {
    const at = place(e);
    const onDisk = disk && Math.hypot(at[0] - disk.at[0], at[1] - disk.at[1]) < RADIUS + 0.06;
    pointer = { onDisk, at, last: at };
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    const at = place(e);
    canvas.style.cursor = disk && Math.hypot(at[0] - disk.at[0], at[1] - disk.at[1]) < RADIUS + 0.06 ? "grab" : "crosshair";
    if (!pointer) return;
    pointer.at = at;
    if (pointer.onDisk) disk.goal = [Math.max(0.2, Math.min(WIDTH - 0.4, at[0])), Math.max(RADIUS + 0.03, Math.min(HEIGHT - RADIUS - 0.03, at[1]))];
  });
  const stop = () => (pointer = null);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);

  function move() {
    if (disk) {
      // The disk follows the pointer, but not faster than 2 cells in a picture.
      const way = [disk.goal[0] - disk.at[0], disk.goal[1] - disk.at[1]];
      const part = Math.min(1, (2 * CELL) / (Math.hypot(...way) || 1));
      const speed = way.map((x) => (part * x) / FRAME);
      disk.at = disk.at.map((x, k) => x + part * way[k]);
      lab.setObstacle(...disk.at, RADIUS, ...speed);
    }
    if (pointer && !pointer.onDisk) {
      const speed = [0, 1].map((k) => Math.max(-6, Math.min(6, (pointer.at[k] - pointer.last[k]) / FRAME)));
      if (Math.hypot(...speed) > 0.05) lab.push(...pointer.at, 0.1, ...speed);
      pointer.last = pointer.at;
    } else if (!disk && time < 2.5) {
      // A spoon stirs the paint at the start, so that you see what the scene does.
      const angle = 5 * time;
      lab.push(WIDTH / 2 + 0.55 * Math.cos(angle), HEIGHT / 2 + 0.28 * Math.sin(angle), 0.16, -2.7 * Math.sin(angle), 1.4 * Math.cos(angle));
    }
    watch.run(() => lab.step(FRAME, rounds.value));
    time += FRAME;
  }

  function paint() {
    let values;
    let table;
    let [scale, shift] = [255, 0];
    if (show.value === "dye") {
      values = lab.dye();
      table = ramp(colors.stage, colors.s1, colors.s1);
      scale = 255 / 2;
    } else if (show.value === "speed") {
      values = lab.speed();
      table = ramp(colors["seq-0"], colors.s1, colors["seq-1"]);
      scale = 255 / (2 * WIND);
    } else {
      values = lab.pressure();
      table = ramp(colors.low, colors.mid, colors.high);
      // The pressure in units of density × speed², from −1 to 1.
      scale = (127.5 * CELL) / (FRAME * WIND * WIND);
      shift = 127.5;
    }
    const open = lab.open();
    const wall = ramp(colors.shape, colors.shape, colors.shape)[0];
    for (let row = 0; row < ROWS; row++) {
      // The first row of an image is on top, and the first row of the fluid at the bottom.
      const to = (ROWS - 1 - row) * COLUMNS;
      for (let i = 0; i < COLUMNS; i++) {
        const cell = row * COLUMNS + i;
        const level = values[cell] * scale + shift;
        // The first column brings the smoke in. It looks like a part of the tunnel.
        image[to + i] = open[cell] || (i === 0 && disk && row > 0 && row < ROWS - 1) ? table[level < 0 ? 0 : level > 255 ? 255 : level | 0] : wall;
      }
    }
    pixels.context.putImageData(pixels.image, 0, 0);
  }

  function draw() {
    paint();
    view.clear();
    pixels.fit(view, { smooth: true });
    const { context: c } = view;
    if (disk) {
      const [x, y, , k] = view.project([...disk.at, 0]);
      c.fillStyle = colors.shape;
      c.strokeStyle = colors.ink;
      c.lineWidth = 2;
      c.beginPath();
      c.arc(x, y, RADIUS * k, 0, 7);
      c.fill();
      c.stroke();
    }
    if (lines.checked) {
      c.strokeStyle = fade(colors.ink, 0.75);
      c.lineWidth = 1.2;
      c.beginPath();
      const starts = disk
        ? Array.from({ length: 15 }, (_, i) => [CELL, ((i + 1) / 16) * HEIGHT])
        : Array.from({ length: 45 }, (_, i) => [(((i % 9) + 0.5) / 9) * WIDTH, ((Math.floor(i / 9) + 0.5) / 5) * HEIGHT]);
      for (const start of starts) {
        const line = lab.streamline(...start, disk ? 260 : 60, disk ? 0.01 : 0.02);
        for (let i = 0; i < line.length; i += 2) {
          const [x, y] = view.project([line[i], line[i + 1], 0]);
          i ? c.lineTo(x, y) : c.moveTo(x, y);
        }
      }
      c.stroke();
    }
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      move();
      draw();
      numbers.set({
        time: `${digits(watch.value, 2)} ms`,
        rate: `${digits((COLUMNS * ROWS) / watch.value / 1000, 2)} million`,
        divergence: `${digits(lab.largestDivergence(), 2)} / s`,
      });
      view.dirty = false;
    },
  };
}
