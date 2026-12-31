// Two numbers become a shape: a map of all codes, the mesh for the place under the pointer, and learning.

import { lineChart } from "../chart.js";
import { iconButton } from "../icons.js";
import { unpack } from "../mesh.js";
import { LOOK, REACH, WORDS, decode, drawCodes, drawMesh, keys, nearest, paints, weights } from "../shape-maker.js";
import { caption, controls, h, readouts, stage } from "../ui.js";
import { View, colors, draggable, mix } from "../view.js";

const CELLS = 32;
/** Milliseconds of learning for each picture. */
const SLICE = 12;
const count = (n) => n.toLocaleString("en");
const limit = (v) => Math.max(-REACH, Math.min(REACH, v));

export function mount(root, { ShapeMaker }) {
  const row = h("div", { class: "triple" });
  root.append(row);
  const box = (title, about, options) => {
    const part = h("div", {}, h("h3", {}, title));
    row.append(part);
    return new View(stage(part, about, "square"), options);
  };
  const map = box("Map of codes", "Each dot is an example. Drag the ring to pick two numbers.", { flat: true, fit: [REACH, REACH] });
  const made = box("What the network makes", "The shape for the two numbers. Drag to turn it.", LOOK);
  const real = box("Nearest example", "The exact shape of the example with the nearest code", LOOK);
  root.append(keys());
  const say = caption(root);
  const bar = controls(root);
  const sliders = ["First number", "Second number"].map((name, k) =>
    bar.slider(name, { min: -REACH, max: REACH, step: 0.01, value: 0, format: (v) => v.toFixed(2) }, (v) => {
      touring = false;
      place[k] = v;
      changed = true;
    }));
  const tour = iconButton(bar, "play", "Walk from word to word", () => (touring = !touring));
  const learn = bar.button("Learn from zero", () => (learning ? stop() : begin()));
  const numbers = readouts(root, { network: "Time of the network", asked: "Questions to it", triangles: "Triangles", size: "Weights" });
  const chartBox = h("div", { hidden: true });
  root.append(chartBox);
  const chart = lineChart(chartBox, { title: "Average mistake of the distance", x: "lessons", y: "mistake", log: true, height: 200 });

  let maker = null;
  let problem = null;
  let place = [0, 0];
  let codes = [];
  let shape = null;
  let example = null;
  let shown = -1;
  let changed = true;
  let touring = false;
  let time = 0;
  let learning = false;
  let history = [];
  let mistakes = [];
  let wait = 0;

  weights().then((bytes) => use(new ShapeMaker(bytes)), (error) => (problem = error));

  function use(next) {
    maker?.free();
    maker = next;
    codes = maker.codes();
    const [decoder] = maker.weights();
    numbers.set({ size: count(decoder) });
    move([codes[0], codes[1]]);
    shown = -1;
    say("Drag the ring over the map. Near a dot, you get a shape like that example. Between two groups, the network has to guess.");
  }

  function move(to) {
    place = to.map(limit);
    sliders.forEach((slider, k) => (slider.value = place[k]));
    changed = true;
  }

  function begin() {
    if (!maker) return;
    use(new ShapeMaker(new Uint8Array()));
    [learning, history, mistakes, touring] = [true, [], [], false];
    learn.textContent = "Stop";
    chartBox.hidden = false;
  }

  function stop() {
    learning = false;
    learn.textContent = "Learn from zero";
  }

  function study(dt) {
    const start = performance.now();
    do mistakes.push(maker.studyShapes());
    while (performance.now() - start < SLICE);
    const [now, all] = maker.progress();
    wait -= dt;
    if (wait > 0) return;
    wait = 0.4;
    codes = maker.codes();
    history.push([now, mistakes.reduce((sum, v) => sum + v, 0) / mistakes.length]);
    mistakes = [];
    chart.update({ series: [{ name: "Mistake", color: "s1", points: history }] });
    say(`Lesson ${count(now)} of ${count(all)}. The codes of the examples move as well, because the network learns them together with its weights.`);
    changed = true;
    shown = -1;
    if (now >= all) stop();
  }

  draggable(map, () => [{ at: [...place, 0], reach: 1e4, move: ([x, y]) => ((touring = false), move([x, y])) }]);

  return {
    redraw: () => (map.dirty = made.dirty = real.dirty = true),
    frame(dt) {
      if (problem) throw problem;
      if (!maker) return;
      if (learning) study(dt);
      if (touring) {
        time += 0.35 * dt;
        const each = codes.length / 2 / WORDS.length;
        // From the first example of a word to the first one of the next word, with a stop at each.
        const [i, t] = [Math.floor(time) % WORDS.length, time % 1];
        const share = Math.min(1, 1.6 * t) ** 2 * (3 - 2 * Math.min(1, 1.6 * t));
        const at = (word, k) => codes[2 * each * (word % WORDS.length) + k];
        move([0, 1].map((k) => at(i, k) + (at(i + 1, k) - at(i, k)) * share));
      }
      if (tour.classList.contains("held") !== touring) tour.classList.toggle("held", touring);
      if (changed) {
        changed = false;
        shape = decode(maker, place, CELLS);
        const near = nearest(codes, place);
        shape.word = near.word;
        if (near.example !== shown) {
          shown = near.example;
          example = unpack(maker.example(shown, CELLS));
          real.dirty = true;
        }
        numbers.set({ network: `${shape.network.toFixed(1)} ms`, asked: `${count(shape.asked)} of ${count((CELLS + 1) ** 3)} places`, triangles: count(shape.mesh.triangles.length / 3) });
        map.dirty = made.dirty = true;
      }
      if (made.dirty) drawMesh(made, shape?.mesh, paints()[shape?.word ?? 0]);
      if (real.dirty) drawMesh(real, example, mix(paints()[nearest(codes, place).word], colors.shape, 0.6));
      if (map.dirty) {
        map.clear();
        drawCodes(map, codes);
        map.dot([...place, 0], 12, colors.ink, { lift: 2 });
        map.dot([...place, 0], 9, colors.stage, { lift: 3 });
        map.dot([...place, 0], 4, colors.ink, { lift: 4 });
        map.flush();
      }
      map.dirty = made.dirty = real.dirty = false;
    },
  };
}
