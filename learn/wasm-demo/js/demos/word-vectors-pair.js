// One training step with five arrows: pull the real neighbor closer, push the random words away.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { fixed, formula, live } from "../language.js";

const NAMES = ["dog", "runs", "red", "soup", "chair"];
const START = [
  [1.3, 0.4],
  [-0.2, 1.4],
  [1.5, -0.5],
  [0.4, -1.3],
  [-1.3, -0.4],
];
const REACH = 2.1;

export function mount(root, { pullArrows, dotProduct }) {
  const canvas = stage(root, "Five arrows from the middle, and how the next step moves them");
  canvas.classList.add("grab");
  legend(root, [["s1", "The word in the middle"], ["s3", "Its real neighbor"], ["s2", "Random words"]]);
  const bar = controls(root);
  const rate = bar.slider("Step size", { min: 0.05, max: 1, step: 0.05, value: 0.4, format: (v) => v.toFixed(2) }, () => (dirty = true));
  bar.button("One step", () => (moving = true));
  const auto = bar.button("Keep going", () => {
    going = !going;
    auto.textContent = going ? "Stop" : "Keep going";
  });
  bar.button("Reset", () => {
    arrows = START.map((a) => [...a]);
    steps = 0;
    dirty = true;
  });
  const say = caption(root);
  const numbers = readouts(root, { steps: "Steps", loss: "Loss", real: "Probability: dog and runs are neighbors", random: "The same for red, soup, chair" });
  const box = h("div");
  root.append(box);
  const show = formula(box,
    "loss = −ln <var>σ</var>(<var>a</var> · <var>b</var>) − sum over the random words of ln <var>σ</var>(−<var>a</var> · <var>r</var>)", [
      ["<var>a</var>", "arrow of the word in the middle"],
      ["<var>b</var>", "arrow of its real neighbor"],
      ["<var>r</var>", "arrow of a random word"],
      ["<var>σ</var>(<var>x</var>) = 1 / (1 + e<sup>−<var>x</var></sup>)", "turns any number into a probability"],
    ]);

  const view = new View(canvas, { flat: true, fit: [REACH, 1.75] });
  let arrows = START.map((a) => [...a]);
  let steps = 0;
  let moving = false;
  let going = false;
  let dirty = true;

  const next = () => {
    const flat = pullArrows(Float32Array.from(arrows.flat()), rate.value);
    return {
      after: arrows.map((_, i) => [flat[2 * i], flat[2 * i + 1]]),
      losses: [...flat.slice(2 * arrows.length)],
    };
  };
  const toneOf = (i) => (i === 0 ? "s1" : i === 1 ? "s3" : "s2");

  draggable(view, () => arrows.map(([x, y], i) => ({
    at: [x, y, 0], reach: 32,
    move: ([px, py]) => {
      const keep = (v, most) => Math.max(-most, Math.min(most, v));
      arrows[i] = [keep(px, REACH - 0.1), keep(py, 1.65)];
      dirty = true;
    },
  })));

  function draw() {
    view.clear();
    const { after, losses } = next();
    view.line([-REACH, 0, 0], [REACH, 0, 0], colors.line, 1, { lift: -2 });
    view.line([0, -REACH, 0], [0, REACH, 0], colors.line, 1, { lift: -2 });
    arrows.forEach(([x, y], i) => {
      const color = colors[toneOf(i)];
      view.arrow([0, 0, 0], [x, y, 0], color, i ? 2.5 : 4);
      const [dx, dy] = [after[i][0] - x, after[i][1] - y];
      if (Math.hypot(dx, dy) > 0.02) {
        view.line([0, 0, 0], [...after[i], 0], fade(color, 0.35), 2, { dash: [5, 5] });
        view.arrow([x, y, 0], [dx, dy, 0], colors.ink, 1.5, 1);
      }
      view.text([x, y, 0], NAMES[i], { dx: x < 0 ? -10 : 10, dy: y < 0 ? 18 : -8, align: x < 0 ? "right" : "left" });
    });
    view.flush();

    // The loss of a pair is −ln of the probability of the right answer.
    const right = losses.map((loss) => Math.exp(-loss));
    const total = losses.reduce((a, b) => a + b, 0);
    numbers.set({ steps, loss: fixed(total), real: fixed(right[0]), random: right.slice(1).map((p) => fixed(1 - p)).join(", ") });
    const products = arrows.slice(1).map((arrow) => dotProduct(Float32Array.from(arrows[0]), Float32Array.from(arrow)));
    show([
      `<var>a</var> · <var>b</var> = ${fixed(arrows[0][0])} · ${fixed(arrows[1][0])} + ${fixed(arrows[0][1])} · ${fixed(arrows[1][1])} = ${live(fixed(products[0]), "s3")}, and <var>σ</var> = ${live(fixed(right[0]), "s3")}`,
      `loss = ${losses.map((loss, i) => live(fixed(loss), i ? "s2" : "s3")).join(" + ")} = ${live(fixed(total))}`,
      `step for “runs” = ${rate.value.toFixed(2)} · (1 − ${fixed(right[0])}) · <var>a</var> = (${fixed(after[1][0] - arrows[1][0])}, ${fixed(after[1][1] - arrows[1][1])})`,
    ].map((line) => `<div>${line}</div>`).join(""));
    say(right[0] > 0.9 && right.slice(1).every((p) => p > 0.8)
      ? "Now “dog” and “runs” point the same way, and the random words point away. The steps get smaller and smaller."
      : "The thin arrows show the next step. “runs” moves in the direction of “dog”, and the random words move against it. “dog” gets the sum of all pulls and pushes.");
  }

  let wait = 0;
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait += dt;
      if (moving || (going && wait > 0.12)) {
        arrows = next().after;
        steps += 1;
        moving = false;
        wait = 0;
        dirty = true;
        if (steps >= 200) {
          going = false;
          auto.textContent = "Keep going";
        }
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
