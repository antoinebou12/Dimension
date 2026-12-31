// DFSPH with and without its second solver. The colors show what the flow is about to do.

import { diverging } from "../view.js";
import { controls, h, legend, readouts } from "../ui.js";
import { icon, iconButton } from "../icons.js";
import { dam, percent, tank } from "../firm-water.js";

const STEP = 0.004;
/** Pictures for each step. */
const SLOW = 4;
/** Change of the density in a step that gets the full color. */
const FULL = 0.01;
const LANES = [["one", "Only the density", false], ["both", "Density and flow", true]];

export function mount(root, wasm) {
  const row = h("div", { class: "pair" });
  root.append(row);
  const lanes = LANES.map(([key, name, both]) => {
    const cell = h("div", { "data-lane": key }, h("h3", {}, name));
    row.append(cell);
    return {
      key,
      both,
      tank: tank(cell, `A dam breaks. ${name} solved. Colors show where the flow squeezes the water.`),
      numbers: readouts(cell, { [`${key}-next`]: "The next step would squeeze it by", [`${key}-rounds`]: "Average rounds in a step", [`${key}-error`]: "Average error" }),
    };
  });
  legend(root, [["low", "The flow squeezes it"], ["mid", "It stays as it is"], ["high", "The flow pulls it apart"]]);
  const bar = controls(root);
  const play = iconButton(bar, "pause", "Pause", () => run(!running));
  iconButton(bar, "next", "One step", () => {
    run(false);
    move();
  });
  iconButton(bar, "again", "Break the dam again", () => restart());
  let [running, wait] = [true, 0];

  function run(on) {
    running = on;
    const words = on ? "Pause" : "Play";
    play.title = words;
    play.setAttribute("aria-label", words);
    play.replaceChildren(icon(on ? "pause" : "play"));
  }

  function restart() {
    for (const lane of lanes) {
      lane.run?.water.free();
      lane.run = dam(wasm, "dfsph");
      lane.run.water.setCorrectFlow(lane.both);
      Object.assign(lane, { steps: 0, rounds: [0, 0], error: 0 });
    }
    draw();
  }

  function move() {
    for (const lane of lanes) {
      const { water } = lane.run;
      water.step(STEP);
      lane.steps++;
      lane.error += water.error();
      water.rounds().forEach((n, i) => (lane.rounds[i] += n));
    }
    draw();
  }

  function draw() {
    for (const { key, both, run, tank, numbers, steps, rounds, error } of lanes) {
      const { water } = run;
      const changes = [...water.squeezing()].map((rate) => rate * STEP);
      tank.draw(water.positions(), changes.map((c) => 0.5 - (0.5 * c) / FULL), (t) => diverging(2 * t - 1));
      const more = changes.reduce((sum, c) => sum + Math.max(0, c), 0) / changes.length;
      const needed = rounds.slice(0, both ? 2 : 1).map((n) => (n / Math.max(1, steps)).toFixed(1));
      numbers.set({ [`${key}-next`]: percent(more), [`${key}-rounds`]: needed.join(" + "), [`${key}-error`]: percent(error / Math.max(1, steps)) });
    }
  }

  restart();
  return {
    redraw: draw,
    frame() {
      if (running && ++wait % SLOW === 0) move();
    },
  };
}
