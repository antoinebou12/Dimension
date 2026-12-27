// A casino swaps its die in secret: what the numbers alone tell about it, now and in hindsight.

import { View, colors, fade } from "../view.js";
import { Plot, label } from "../plot.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";

const LENGTH = 120;
const DICE = ["fair", "loaded"];
const percent = (x) => `${Math.round(100 * x)}%`;

export function mount(root, { CasinoLab }) {
  const canvas = stage(root, "120 throws of a die, the chance of the loaded die at each one, and the most likely story");
  legend(root, [["s2", "Chance of the loaded die, from the throws so far"], ["s1", "The same in hindsight, from all throws"], ["s3", "Most likely story"]]);
  const say = caption(root);
  const row = controls(root);
  const six = row.slider("Sixes of the loaded die", { min: 17, max: 100, value: 50, format: (v) => `${v}%` }, () => change());
  const cheat = row.slider("Chance to take the loaded die", { min: 1, max: 50, value: 5, format: (v) => `${v}%` }, () => change());
  const stop = row.slider("Chance to put it back", { min: 1, max: 50, value: 10, format: (v) => `${v}%` }, () => change());
  const truth = row.toggle("Show the truth", true, () => (view.dirty = true));
  row.button("New throws", () => {
    seed++;
    change();
  });
  const out = readouts(root, { now: "Right, from the throws so far", later: "Right, in hindsight", story: "Right, with the most likely story" });
  const view = new View(canvas, { flat: true });

  let seed = 11;
  let data = null;
  let hover = null;

  function change() {
    const lab = new CasinoLab(cheat.value / 100, stop.value / 100, six.value / 100, LENGTH, seed);
    data = { numbers: lab.numbers(), hidden: lab.hidden(), now: lab.soFar(), later: lab.inHindsight(), story: lab.bestStory() };
    lab.free();
    const right = (guess) => percent(data.hidden.reduce((sum, die, i) => sum + Number(guess(i) === die), 0) / LENGTH);
    out.set({ now: right((i) => Number(data.now[i] > 0.5)), later: right((i) => Number(data.later[i] > 0.5)), story: right((i) => data.story[i]) });
    explain();
  }

  function explain() {
    view.dirty = true;
    if (hover !== null) {
      const i = hover;
      say(`Throw ${i + 1} shows a ${data.numbers[i]}. The loaded die has a chance of ${percent(data.now[i])} so far and ${percent(data.later[i])} in hindsight. In truth, the die is ${DICE[data.hidden[i]]}.`);
    } else if (six.value <= 18) say("Both dice are the same now, so no number tells anything. Only the usual share of cheating is left as a guess.");
    else say("A single six means little, but many sixes close together do. In hindsight, the change is easier to see, because the later throws help too. Point at a throw to read it.");
  }

  function plotOf() {
    return new Plot(view, { x: [0, LENGTH], y: [0, 1], box: [52, 52, -14, -96] });
  }

  function draw() {
    view.clear();
    const { context: c } = view;
    const plot = plotOf();
    const wide = (plot.right - plot.left) / LENGTH;
    label(c, plot.left, 16, "Throws, with the sixes in black", { color: colors.muted, light: true });
    data.numbers.forEach((number, i) => {
      const x = plot.px(i + 0.5);
      if (wide > 6.5) {
        c.font = `${number === 6 ? 700 : 400} ${Math.min(13, 1.5 * wide)}px system-ui, sans-serif`;
        c.textAlign = "center";
        c.fillStyle = number === 6 ? colors.ink : fade(colors.muted, 0.75);
        c.fillText(number, x, 36);
      } else {
        c.fillStyle = number === 6 ? colors.ink : fade(colors.muted, 0.3);
        c.fillRect(x - 0.35 * wide, 38 - 2.4 * number, 0.7 * wide, 2.4 * number);
      }
    });
    plot.axes({ ys: [0, 0.5, 1], formatY: percent, xs: [] });
    const line = (values, color) => plot.line(Array.from(values, (v, i) => [i + 0.5, v]), color, 2.4);
    line(data.now, colors.s2);
    line(data.later, colors.s1);

    const strip = (top, values, color, name) => {
      label(c, plot.left, top - 5, name, { color: colors.muted, light: true });
      c.fillStyle = fade(colors.muted, 0.2);
      c.fillRect(plot.left, top, plot.right - plot.left, 15);
      c.fillStyle = color;
      values.forEach((die, i) => die && c.fillRect(plot.px(i), top, wide + 0.6, 15));
    };
    strip(plot.bottom + 22, data.story, colors.s3, "Most likely story: loaded die where it is green");
    if (truth.checked) strip(plot.bottom + 62, data.hidden, colors.ink, "Truth: loaded die where it is dark");
    if (hover !== null) plot.stroke([[plot.px(hover + 0.5), 42], [plot.px(hover + 0.5), plot.bottom + 80]], colors.muted, 1);
    view.flush();
  }

  canvas.addEventListener("pointermove", (e) => {
    const plot = plotOf();
    const i = Math.floor(plot.at(e.clientX - canvas.getBoundingClientRect().left, 0)[0]);
    const next = i >= 0 && i < LENGTH ? i : null;
    if (next !== hover) {
      hover = next;
      explain();
    }
  });
  canvas.addEventListener("pointerleave", () => {
    hover = null;
    explain();
  });

  change();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
