// The same ball falls into jelly, snow, sand and water at the same time.

import { INKS } from "../materials.js";
import { Grains } from "../spheres.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";
import { View } from "../view.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { HARD, NAMES, SANDY, budget, palette } from "./mpm-3d.js";

const [CELLS, ROWS, CELL] = [8, 13, 0.055];
const [SIDE, H] = [CELLS * CELL, ROWS * CELL];
const LEVEL = 0.275;
const RADIUS = 0.075;
const SHOWN = ["jelly", "snow", "sand", "water"];
const LIMITS = { snow: 10, sand: 35 };
const LONG = 3;

const title = (name) => name[0].toUpperCase() + name.slice(1);

export function mount(root, { Mpm3Lab }) {
  const canvas = stage(root, "Four glass tanks in a row with jelly, snow, sand and water, and a ball in each", "tall");
  const view = new View(canvas, { target: [2 * SIDE, 0.42 * H, SIDE / 2], fit: [1.02, 0.52], yaw: 0.22, pitch: 0.24 });
  const grains = new Grains(view, { tank: [4 * SIDE, H, SIDE], radius: 0.31 * CELL, parts: 4 });
  root.style.setProperty("--grains", SANDY);
  const ink = (name) => (name === "sand" ? "grains" : INKS[name]);
  legend(root, SHOWN.map((name) => [ink(name), title(name)]));
  const bar = controls(root);
  const ball = bar.select("Ball of", Object.keys(HARD).map((name) => [name, title(name)]), "stone", () => restart());
  const fall = bar.slider("Fall height", { min: 5, max: 30, step: 5, value: 20, format: (v) => `${v} cm` }, () => restart());
  const cut = bar.slider("Cut away", { min: 0, max: 90, step: 5, value: 50, format: (v) => `${v} %` });
  iconButton(bar, "again", "Drop again", () => restart());
  const chart = lineChart(root, { title: "Lowest point of the ball above the floor", x: "Time in s", y: "Height in cm", height: 220, format: (v) => digits(v, 3) });
  const out = readouts(root, Object.fromEntries(SHOWN.map((name) => [name, `Volume of the ${name}`])));
  const say = caption(root);
  say("Jelly throws the ball back. Snow gets denser below the ball and stays so. Sand moves aside until it carries the ball. Water lets it sink, unless the ball is lighter than water.");

  let labs, clock, lines;

  function restart() {
    labs?.forEach((lab) => lab.free());
    const [density, kind] = HARD[ball.value];
    labs = SHOWN.map((name) => {
      const lab = new Mpm3Lab(CELLS, ROWS, CELLS, CELL);
      lab.addMaterial(name, 1, LIMITS[name] ?? 0, name === "water" ? 0.001 : 0);
      lab.setWorld(0, -9.81, 0, 0.55, false);
      lab.addBlock(0, new Float32Array([0, 0, 0, SIDE, LEVEL, SIDE]));
      lab.setSpheres(new Float32Array([SIDE / 2, LEVEL + RADIUS + fall.value / 100, SIDE / 2, RADIUS, 0, 0, 0, (density * 4 * Math.PI * RADIUS ** 3) / 3]));
      return Object.assign(lab, { slot: NAMES.indexOf(name), late: 0 });
    });
    lines = SHOWN.map(() => []);
    clock = 0;
    grains.ball = kind;
  }

  function move(dt) {
    const start = performance.now();
    const step = Math.min(dt, 1 / 60) / 3;
    // All tanks stay at the same time. On a slow computer, all of them are slower.
    for (let part = 0; part < 3 && performance.now() - start < budget(dt); part++) {
      for (const lab of labs) lab.advance(step);
      clock += step;
      labs.forEach((lab, i) => lines[i].push([clock, 100 * (lab.spheres()[1] - RADIUS)]));
    }
  }

  function draw() {
    const count = labs.map((lab) => lab.count);
    const all = count.reduce((a, b) => a + b, 0);
    const [places, kinds] = [new Float32Array(3 * all), new Uint8Array(all)];
    let from = 0;
    labs.forEach((lab, i) => {
      const own = lab.places();
      for (let k = 0; k < own.length; k += 3) own[k] += i * SIDE;
      places.set(own, 3 * from);
      kinds.fill(lab.slot, from, from + count[i]);
      from += count[i];
    });
    view.clear();
    grains.render({
      places,
      kinds,
      palette: palette(),
      balls: labs.map((lab, i) => {
        const [x, y, z] = lab.spheres();
        return { place: [x + i * SIDE, y, z], radius: RADIUS, kind: grains.ball };
      }),
      cut: cut.value ? SIDE * (1 - cut.value / 100) : undefined,
    });
    view.flush();
  }

  const plot = () => chart.update({ series: lines.map((points, i) => ({ name: title(SHOWN[i]), color: ink(SHOWN[i]), points })) });

  let told = 0;
  restart();
  return {
    redraw() {
      draw();
      plot();
    },
    frame(dt) {
      if (clock < LONG) move(dt);
      draw();
      told -= dt;
      if (told > 0) return;
      told = 0.15;
      plot();
      out.set(Object.fromEntries(labs.map((lab, i) => [SHOWN[i], `${Math.round(100 * lab.volumeShare(0))} %`])));
    },
  };
}
