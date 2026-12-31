// The same dam breaks in four tanks. Each one has its own way to find the pressure.

import { colors, mix } from "../view.js";
import { controls, h, legend, readouts } from "../ui.js";
import { iconButton } from "../icons.js";
import { METHODS, dam, percent, squeezed, tank } from "../firm-water.js";

/** Seconds of water for a picture: half as fast as real water. */
const FRAME = 1 / 120;
/** Milliseconds of computing for a picture. With more, all tanks get slower together. */
const BUDGET = 14;
/** The numbers are averages over about this many seconds of water. */
const MEMORY = 0.1;

export function mount(root, wasm) {
  const row = h("div", { class: "pair", style: "grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr))" });
  root.append(row);
  const lanes = METHODS.map(([method, name, color]) => {
    const cell = h("div", { "data-lane": method }, h("h3", {}, h("i", { class: "key", style: `background: var(--${color})` }), name));
    row.append(cell);
    return {
      method,
      tank: tank(cell, `A dam breaks, solved with ${name}`),
      numbers: readouts(cell, { [`${method}-error`]: "Squeezed by", [`${method}-rounds`]: "Rounds in a step" }),
    };
  });
  legend(root, [["s1", "Right density"], ["low", "Squeezed by 5 % or more"]]);
  const bar = controls(root);
  const step = bar.slider("Length of a step", { min: 0.5, max: 12, step: 0.5, value: 4, format: (v) => `${v} ms` }, () => restart());
  const show = bar.select("Colors", [["density", "Density"], ["speed", "Speed"]], "density", () => draw());
  iconButton(bar, "again", "Break the dam again", () => restart());
  let [time, pace] = [0, 1];

  function restart() {
    time = 0;
    for (const lane of lanes) {
      lane.run?.water.free();
      Object.assign(lane, { run: dam(wasm, lane.method), time: 0, error: 0, rounds: [0, 0], broken: false });
    }
    draw();
  }

  function move(lane, seconds) {
    while (!lane.broken && lane.time + seconds <= time) {
      const { water } = lane.run;
      water.step(seconds);
      lane.time += seconds;
      lane.broken = lane.run.exploded();
      const share = Math.min(1, seconds / Math.min(MEMORY, lane.time));
      lane.error += share * (water.error() - lane.error);
      water.rounds().forEach((n, i) => (lane.rounds[i] += share * (n - lane.rounds[i])));
    }
  }

  function draw() {
    const speed = show.value === "speed";
    for (const { method, run, tank, numbers, error, rounds, broken } of lanes) {
      const { water } = run;
      const speeds = speed ? water.velocities() : [];
      const values = [...water.densities()].map((d, i) => (speed ? Math.hypot(speeds[2 * i], speeds[2 * i + 1]) / 4 : (d - 1) / 0.05));
      tank.draw(water.positions(), values, speed ? (t) => mix(colors.s1, colors.stage, 0.8 * t) : squeezed);
      const needed = rounds.filter((n) => n > 0).map((n) => n.toFixed(1)).join(" + ");
      numbers.set({ [`${method}-error`]: broken ? "exploded" : percent(error), [`${method}-rounds`]: needed || "none" });
    }
  }

  restart();
  return {
    redraw: draw,
    frame() {
      time += pace * FRAME;
      const start = performance.now();
      for (const lane of lanes) move(lane, step.value / 1000);
      const spent = performance.now() - start;
      pace = Math.min(1, pace + 0.05, (pace * BUDGET) / Math.max(spent, 0.1));
      draw();
    },
  };
}
