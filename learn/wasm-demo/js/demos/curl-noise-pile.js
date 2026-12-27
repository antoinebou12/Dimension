// The same particles in two flows: two unrelated noises, and curl noise.

import { View, colors } from "../view.js";
import { lineChart } from "../chart.js";
import { percent } from "../mesh.js";
import { controls, h, readouts, stage } from "../ui.js";

const COUNT = 4096;
/** Small squares in each direction, about four particles for each. */
const SQUARES = 32;
const LONGEST = 12;

export function mount(root, { CurlSwarm, curlSize }) {
  const size = curlSize();
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const sides = [["Two noises", false, "s2"], ["Curl noise", true, "s1"]].map(([name, curl, color]) => {
    const box = h("div", {}, h("h3", {}, name));
    pair.append(box);
    const view = new View(stage(box, `${name}: particles in a square`, "square"), { flat: true, target: [size / 2, size / 2, 0], fit: [size / 2, size / 2] });
    return { name, curl, color, view, swarm: null, past: [] };
  });
  const out = readouts(root, { time: "Time", naive: "Empty squares, two noises", curl: "Empty squares, curl noise" });
  const row = controls(root);
  const layers = row.slider("Layers", { min: 1, max: 4, value: 2 }, () => start());
  const change = row.toggle("Let the noise change", true, () => start());
  row.button("Start again", () => start());
  const chart = lineChart(root, { title: "Small squares without a single particle", x: "Seconds", y: "Empty", format: percent, height: 200 });
  let time = 0;
  let shown = 0;

  function start() {
    time = shown = 0;
    for (const side of sides) {
      side.swarm?.free();
      side.swarm = new CurlSwarm(COUNT, side.curl);
      side.past = [];
    }
    note();
  }

  function note() {
    for (const side of sides) side.past.push([Number(time.toFixed(2)), side.swarm.empty(SQUARES)]);
    out.set({ time: `${time.toFixed(1)} s`, naive: percent(sides[0].past.at(-1)[1]), curl: percent(sides[1].past.at(-1)[1]) });
    chart.update({ series: sides.map(({ name, color, past }) => ({ name, color, points: past })) });
  }

  function draw() {
    for (const { view, swarm, color } of sides) {
      view.clear();
      const places = swarm.places();
      const c = view.context;
      c.fillStyle = colors[color];
      const [x0, y0] = view.project([0, 0, 0]);
      for (let i = 0; i < places.length; i += 2) c.fillRect(x0 + places[i] * view.scale - 0.9, y0 - places[i + 1] * view.scale - 0.9, 1.8, 1.8);
    }
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      if (time < LONGEST) {
        time += dt;
        for (const { swarm } of sides) swarm.step(5, layers.value, change.checked ? 0.25 * time : 0, dt);
        if (time - shown > 0.25) {
          shown = time;
          note();
        }
      }
      draw();
    },
  };
}
