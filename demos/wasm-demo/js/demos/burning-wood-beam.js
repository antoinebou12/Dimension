// Two beams in the same furnace. One keeps its char, and the other one gets brushed.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const [THICKNESS, PIECES] = [0.1, 100];
const [WOOD, CHAR, EMBER] = ["#b5834f", "#211d1c", "#ff7a1f"];
const ZERO = 273.15;
/** The test ends after so many minutes, and so many pass in one second. */
const [END, PACE] = [60, 3];
/** What engineers count on: millimeters of char for each minute (Eurocode 5). */
const CODE = 0.65;

export function mount(root, { BeamLab, standardFire }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [one, other] = [h("div", {}, h("h3", {}, "From the fire to the cold side")), h("div", {}, h("h3", {}, "How deep the fire gets"))];
  pair.append(one, other);
  const inside = new View(stage(one, "Two beams, cut open. The fire is on the left, and the char grows to the right. A line shows the temperature.", ""), { flat: true });
  const over = new View(stage(other, "Depth of the char over time for both beams, with the rule of the building code", ""), { flat: true });
  legend(other, [["s1", "Keeps its char"], ["s2", "Brushed every minute"], ["muted", "Building code: 0.65 mm per minute"]]);
  const say = caption(root);
  const bar = controls(root);
  const water = bar.slider("Water in the wood", { min: 0, max: 60, step: 2, value: 12, format: (v) => `${v} %` }, () => restart());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { minutes: "Time", furnace: "Furnace", kept: "Char, kept", brushed: "Char, brushed", rate: "Speed, kept" });
  let labs, seconds, past;

  function restart() {
    labs?.forEach((lab) => lab.free());
    labs = [0, 1].map(() => new BeamLab(THICKNESS, PIECES, water.value / 100));
    [seconds, past] = [0, [[0, 0, 0]]];
  }

  function step(dt) {
    const until = Math.min(60 * END, seconds + 60 * PACE * dt);
    while (seconds < until) {
      const time = Math.min(1, until - seconds);
      labs.forEach((lab) => lab.step(time, standardFire(seconds)));
      const before = Math.floor(seconds / 60);
      seconds += time;
      if (Math.floor(seconds / 60) > before) labs[1].brush();
    }
    if (seconds > 60 * past.at(-1)[0]) past.push([seconds / 60, ...labs.map((lab) => 1000 * lab.charred())]);
  }

  /** One beam: its pieces as strips, and the temperature above them. */
  function drawBeam(lab, box, name, last) {
    const plot = new Plot(inside, { x: [0, 1000 * THICKNESS], y: [0, 1000], box });
    const [heat, fresh] = [lab.temperatures(), lab.fresh()];
    const gone = PIECES - heat.length;
    const wide = (1000 * THICKNESS) / PIECES;
    heat.forEach((kelvins, i) => {
      const x = (gone + i) * wide;
      const hot = Math.max(0, Math.min(1, (kelvins - 750) / 500));
      const color = mix(mix(CHAR, WOOD, fresh[i]), EMBER, 0.8 * hot);
      plot.bar(x, x + wide * 1.05, 0, 1000, color);
    });
    plot.axes({ x: last ? "Depth in millimeters" : "", formatY: (v) => `${v} °C`, ys: [0, 300, 1000], grid: false });
    plot.line([[0, 300], [1000 * THICKNESS, 300]], fade("#ffffff", 0.45), 1, [4, 4]);
    plot.clip(() => plot.line([...heat].map((kelvins, i) => [(gone + i + 0.5) * wide, kelvins - ZERO]), "#ffffff", 2.5));
    plot.label(plot.right - 6, plot.top + 16, name, { align: "right" });
  }

  function explain(kept, brushed) {
    if (seconds < 240) return "The furnace is already hotter than 500 °C, but behind the first millimeters the wood is as cold as before. It conducts heat 400 times worse than steel.";
    if (seconds < 60 * END) return "Char is full of holes and lets even less heat through. The beam that keeps it is protected. Where the char is taken off, the fire always finds fresh wood.";
    return `After an hour, ${Math.round(1000 * THICKNESS - kept)} of 100 mm are still good wood, and it is still cold. So engineers simply make a beam ${Math.round(CODE * END)} mm thicker on each side that can burn. ${brushed > 99 ? "Without its char, the beam is gone." : ""}`;
  }

  function draw() {
    const [kept, brushed] = labs.map((lab) => 1000 * lab.charred());
    inside.clear();
    const middle = Math.round(inside.height / 2);
    drawBeam(labs[0], [58, 12, -12, middle - 14], "Keeps its char", false);
    drawBeam(labs[1], [58, middle + 14, -12, -36], "Brushed", true);
    over.clear();
    const plot = new Plot(over, { x: [0, END], y: [0, 100], box: [44, 12, -12, -36] });
    plot.axes({ x: "Minutes in the furnace", formatY: (v) => `${v}`, y: "" });
    plot.clip(() => {
      plot.line([[0, 0], [END, CODE * END]], colors.muted, 2, [6, 5]);
      plot.line(past.map((p) => [p[0], p[2]]), colors.s2, 2.5);
      plot.line(past.map((p) => [p[0], p[1]]), colors.s1, 2.5);
    });
    numbers.set({
      minutes: `${Math.round(seconds / 60)} min`,
      furnace: `${Math.round(standardFire(seconds) - ZERO)} °C`,
      kept: `${kept.toFixed(1)} mm`,
      brushed: `${brushed.toFixed(1)} mm`,
      rate: seconds > 300 ? `${(kept / (seconds / 60)).toFixed(2)} mm/min` : "–",
    });
    say(explain(kept, brushed));
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (seconds < 60 * END) step(dt);
      draw();
    },
  };
}
