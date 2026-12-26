// The edge detector of Canny, one step after the other, with its final result next to it.

import { View, colors, rgb } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const [WIDTH, HEIGHT] = [256, 192];
const NOISE = 0.02;
const [WEAK, LINKED, STRONG] = [1, 2, 3];
const STEPS = [
  ["Picture", "Start with the brightness of each pixel."],
  ["Blur", "Blur the picture a little, so that noise and fine texture do not look like edges."],
  ["Strength of the change", "Two Sobel filters measure how much the brightness changes per pixel, and in which direction. Bright lines are strong changes, but they are several pixels wide."],
  ["Thin lines", "Look at the two neighbors across the line. A pixel stays only if it is the strongest of the three, so the lines become thin."],
  ["Two thresholds", "Blue pixels are above the high threshold and stay. Orange pixels lie between both thresholds and have to wait. The rest is gone."],
  ["Follow the lines", "Walk from each blue pixel along its neighbors. Orange pixels on the way stay and become green. The other orange pixels are noise or texture and go away."],
];

export function mount(root, { testPictureGray, cannySteps }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  const title = h("h3");
  left.append(title);
  const current = new View(stage(left, "The picture after the chosen step"), { flat: true });
  right.append(h("h3", {}, "The edges in the end"));
  const final = new View(stage(right, "All edges that the algorithm has found"), { flat: true });
  legend(root, [["s1", "Strong"], ["s2", "Weak"], ["s3", "Weak, but connected to a strong one"]]);
  const steps = player(root, { label: "Step", interval: 2.6, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { edges: "Edge pixels", strong: "Strong", linked: "Weak and connected", dropped: "Weak and dropped" });
  const bar = controls(root);
  const blur = bar.slider("Blur", { min: 0, max: 4, step: 0.2, value: 1.2, format: (v) => `${v.toFixed(1)} pixels` }, () => compute());
  const low = bar.slider("Low threshold", { min: 1, max: 50, value: 4 }, () => {
    high.value = Math.max(high.value, low.value);
    compute();
  });
  const high = bar.slider("High threshold", { min: 1, max: 50, value: 12 }, () => {
    low.value = Math.min(low.value, high.value);
    compute();
  });
  const noise = bar.toggle("Noise", false, () => compute());

  const [picture, result] = [new Pixels(WIDTH, HEIGHT), new Pixels(WIDTH, HEIGHT)];
  let image = [];
  let parts = [];
  let dirty = true;

  function compute() {
    image = testPictureGray(WIDTH, HEIGHT, noise.checked ? NOISE : 0);
    const all = cannySteps(image, WIDTH, blur.value, low.value, high.value);
    const count = WIDTH * HEIGHT;
    parts = Array.from({ length: 6 }, (_, k) => all.subarray(k * count, (k + 1) * count));
    const tally = [0, 0, 0, 0];
    for (const decision of parts[5]) tally[decision] += 1;
    numbers.set({ edges: tally[LINKED] + tally[STRONG], strong: tally[STRONG], linked: tally[LINKED], dropped: tally[WEAK] });
    steps.setMax(STEPS.length - 1);
    dirty = true;
  }

  function draw() {
    const [smooth, , , strength, thin, decision] = parts;
    const empty = rgb(colors.stage);
    const [blue, orange, green] = [colors.s1, colors.s2, colors.s3].map(rgb);
    // A root makes weak changes visible next to strong ones.
    const light = (v) => 255 * Math.sqrt(Math.min(1, v / 50));
    const drawing = [
      () => picture.gray(image),
      () => picture.gray(smooth),
      () => picture.gray(strength.map(light)),
      () => picture.gray(thin.map(light)),
      () => picture.paint((i) => [empty, orange, orange, blue][decision[i]]),
      () => picture.paint((i) => [empty, empty, green, blue][decision[i]]),
    ];
    drawing[steps.step]();
    result.paint((i) => [empty, empty, green, blue][decision[i]]);
    current.clear();
    picture.fit(current);
    final.clear();
    result.fit(final);
    title.textContent = STEPS[steps.step][0];
    say(STEPS[steps.step][1]);
  }

  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !current.dirty && !final.dirty) return;
      draw();
      dirty = current.dirty = final.dirty = false;
    },
  };
}
