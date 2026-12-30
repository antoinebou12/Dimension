// One step of a muscle with an elastic tendon: how the program finds the length of the fibers.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { Plot, label } from "../plot.js";
import { flesh, tendon } from "../muscle-arm.js";

/** Halvings that the player shows. The program does 48 of them. */
const ROUNDS = 16;
/** Lengths of the picture in meters, and the largest force in newtons. */
const [LEAST, MOST, STRONG] = [0, 0.34, 1700];
const STEPS = [["1", "1 s, until nothing moves"], ["0.02", "20 ms"], ["0.001", "1 ms, as in the arm"]];
const cm = (x) => `${(100 * x).toFixed(1)} cm`;

export function mount(root, { muscleHalvings, muscleBalance }) {
  const view = new View(stage(root, "The force of the fibers and the force of the tendon for each length that the fibers could have. The answer is where both curves cross."), { flat: true });
  legend(root, [["s1", "Fibers"], ["s2", "Tendon"], ["s3", "Here the answer has to be"]]);
  const steps = player(root, { label: "Halving", interval: 1.1, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const active = bar.slider("Activation", { min: 0, max: 100, step: 5, value: 80, format: (v) => `${v} %` }, () => update());
  const whole = bar.slider("Muscle with its tendon", { min: 240, max: 330, step: 5, value: 290, format: (v) => `${(v / 10).toFixed(1)} cm` }, () => update());
  const before = bar.slider("Fibers before the step", { min: 80, max: 180, step: 5, value: 150, format: (v) => `${(v / 10).toFixed(1)} cm` }, () => update());
  const time = bar.select("Length of the step", STEPS, "1", () => update());
  const numbers = readouts(root, { fibers: "Pull of the fibers in the middle", tendon: "Pull of the tendon", range: "Range that is left" });

  const lengths = Float64Array.from({ length: 341 }, (_, i) => LEAST + ((MOST - LEAST) * i) / 340);
  let [ranges, curves] = [null, null];

  const setup = () => [active.value / 100, before.value / 1000, whole.value / 1000, Number(time.value)];
  function update() {
    ranges = muscleHalvings(...setup(), ROUNDS + 1);
    curves = muscleBalance(...setup(), lengths);
    steps.setMax(ROUNDS);
  }

  /** The range of this round, its middle, and both forces there. */
  function now() {
    const [low, high] = ranges.subarray(2 * steps.step, 2 * steps.step + 2);
    const middle = (low + high) / 2;
    return { low, high, middle, forces: muscleBalance(...setup(), Float64Array.of(middle)) };
  }

  function show() {
    const { low, high, middle, forces: [one, two] } = now();
    numbers.set({ fibers: `${Math.round(one)} N`, tendon: `${Math.round(two)} N`, range: `${(1000 * (high - low)).toFixed(high - low < 0.01 ? 2 : 0)} mm` });
    if (steps.step === ROUNDS) say(`Found: ${cm(middle)}. The fibers and the tendon pull equally hard now, as two links of one chain have to. After 48 halvings, the error is smaller than an atom.`);
    else if (one > two) say(`Try the middle, ${cm(middle)}. The fibers pull harder than the tendon, so they would get shorter. The answer is on the left. Throw away the right half.`);
    else say(`Try the middle, ${cm(middle)}. The tendon is stretched so far that it pulls harder than the fibers. The answer is on the right. Throw away the left half.`);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const { low, high, middle, forces } = now();
    const plot = new Plot(view, { x: [LEAST, MOST], y: [0, STRONG], box: [52, 74, -16, -38] });
    plot.bar(low, high, 0, STRONG, fade(colors.s3, 0.18));
    plot.axes({ x: "Length of the fibers after the step", y: "N", formatX: (v) => `${Math.round(100 * v)} cm` });
    plot.clip(() => {
      for (const [k, color] of [[0, colors.s1], [1, colors.s2]]) plot.line(Array.from(lengths, (x, i) => [x, curves[2 * i + k]]), color, 2.5);
    });
    plot.line([[middle, 0], [middle, STRONG]], colors.ink, 1.5, [4, 4]);
    plot.dot([middle, Math.min(STRONG, forces[0])], 6, colors.s1);
    plot.dot([middle, Math.min(STRONG, forces[1])], 6, colors.s2);
    drawChain(plot, middle);
    view.flush();
  }

  /** The muscle above the plot, on the same scale: red fibers, and then the bright tendon. */
  function drawChain(plot, middle) {
    const { c } = plot;
    const [from, to, end] = [plot.px(0), plot.px(middle), plot.px(whole.value / 1000)];
    const y = 34;
    const bar = (a, b, height, color) => {
      c.fillStyle = color;
      c.beginPath();
      c.roundRect(a, y - height / 2, Math.max(1, b - a), height, Math.min(6, height / 2));
      c.fill();
      c.strokeStyle = colors.muted;
      c.lineWidth = 1;
      c.stroke();
    };
    bar(to - 2, end, 8, tendon());
    bar(from, to, 22, flesh(active.value / 100));
    for (const [x, high] of [[from, 34], [end, 34]]) plot.stroke([[x, y - high / 2], [x, y + high / 2]], colors.ink, 3);
    label(c, from + 4, 14, "Fibers", { light: true, color: colors.muted });
    label(c, end - 4, 14, "Tendon", { align: "right", light: true, color: colors.muted });
  }

  update();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
