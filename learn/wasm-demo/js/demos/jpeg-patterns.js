// A block as a sum of 64 cosine patterns, one more with each step.

import { View, colors } from "../view.js";
import { caption, controls, digits, h, player, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const WIDTH = 256;
const HEIGHT = 192;
const BLOCKS = {
  tower: ["Top of the tower", [6, 4]],
  gable: ["Roof of the house", [18, 7]],
  sea: ["Sea", [13, 17]],
  sky: ["Sky", [20, 2]],
};
const minus = (v) => String(v).replace("-", "−");

export function mount(root, { testPicture, jpegBlock, jpegAddPatterns, jpegZigzag }) {
  const split = h("div", { class: "triple" });
  root.append(split);
  const views = [
    ["All 64 patterns", "All 64 patterns of the block. The added ones have a frame."],
    ["Sum so far", "The sum of the patterns so far"],
    ["The block", "The brightness of the original block"],
  ].map(([title, label]) => {
    const box = h("div");
    split.append(box);
    box.append(h("h3", {}, title));
    return new View(stage(box, label, "low"), { flat: true });
  });
  const steps = player(root, { label: "Patterns", interval: 0.18, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { amount: "Amount of this pattern", error: "Average error of a pixel" });
  const bar = controls(root);
  const which = bar.select("Block", Object.entries(BLOCKS).map(([id, [name]]) => [id, name]), "tower", () => {
    steps.restart();
    compute();
  });

  const rgbs = testPicture(WIDTH, HEIGHT);
  const zigzag = jpegZigzag();
  const patterns = Array.from({ length: 64 }, () => new Pixels(8, 8));
  const [sum, block] = [new Pixels(8, 8), new Pixels(8, 8)];
  let centered = [];
  let coefficients = [];
  let dirty = true;

  function compute() {
    const all = jpegBlock(rgbs, WIDTH, ...BLOCKS[which.value][1], 0, 50);
    centered = all.slice(0, 64);
    coefficients = all.slice(64, 128);
    block.gray(centered.map((v) => v + 128));
    patterns.forEach((pattern, i) => {
      const one = new Float32Array(64);
      one[i] = coefficients[i];
      pattern.gray(jpegAddPatterns(one, 64).map((v) => v + 128));
    });
    steps.setMax(64);
    dirty = true;
  }

  function draw() {
    const count = steps.step;
    const soFar = jpegAddPatterns(coefficients, count);
    sum.gray(soFar.map((v) => v + 128));
    const [all, left, right] = views;
    all.clear();
    const c = all.context;
    const size = Math.floor((Math.min(all.width, all.height) - 8) / 8);
    const [x0, y0] = [(all.width - 8 * size) / 2, (all.height - 8 * size) / 2];
    const added = new Set(zigzag.slice(0, count));
    patterns.forEach((pattern, i) => {
      const [x, y] = [x0 + (i % 8) * size, y0 + Math.floor(i / 8) * size];
      pattern.draw(c, x + 2, y + 2, size - 4, size - 4);
      if (!added.has(i)) return;
      c.strokeStyle = i === zigzag[count - 1] ? colors.s2 : colors.s1;
      c.lineWidth = i === zigzag[count - 1] ? 3 : 1.5;
      c.strokeRect(x + 1, y + 1, size - 2, size - 2);
    });
    left.clear();
    sum.fit(left, { margin: 4 });
    right.clear();
    block.fit(right, { margin: 4 });

    const error = soFar.reduce((s, v, i) => s + Math.abs(v - centered[i]), 0) / 64;
    const at = zigzag[count - 1];
    numbers.set({ amount: count ? minus(digits(coefficients[at], 3)) : "–", error: digits(error, 2) });
    if (count === 0) say("Without any pattern, the block is plain gray.");
    else if (count === 1) say("The first pattern has the same value everywhere. It is the average of the block.");
    else if (count === 64) say("With all 64 patterns, the block is back. The transform itself loses nothing.");
    else say(`Pattern ${count} changes its sign ${times(at % 8)} from left to right and ${times(Math.floor(at / 8))} from top to bottom.`);
  }
  const times = (n) => (n === 1 ? "once" : `${n} times`);

  compute();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !views.some((v) => v.dirty)) return;
      draw();
      dirty = false;
      views.forEach((v) => (v.dirty = false));
    },
  };
}
