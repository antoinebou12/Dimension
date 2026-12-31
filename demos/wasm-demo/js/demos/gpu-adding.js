// Many workers add to the same number: without any order, and with whole numbers.

import { colors, fade } from "../view.js";
import { box, letters, setHeight, sheet } from "../flat.js";
import { caption, controls, digits, legend, player, readouts } from "../ui.js";

const SHARES = [0.3, 0.29, 0.22, 0.13, 0.32, 0.08, 0.39, 0.07, 0.37, 0.21, 0.34, 0.3, 0.11, 0.28, 0.08, 0.15];

export function mount(root, { addWhole, addInARace }) {
  const view = sheet(root, "Sixteen workers with their shares, and the sums that they get");
  const steps = player(root, { label: "Group", interval: 1.2, onChange: () => (view.dirty = true) });
  const say = caption(root);
  legend(root, [["s1", "Works now"], ["s2", "Gets lost"], ["s3", "Counts"]]);
  const numbers = readouts(root, { right: "Right sum", race: "Sum without order", whole: "Whole number in the node", back: "Back as a normal number", error: "Its error" });
  const bar = controls(root);
  const together = bar.select("Workers at once", [["1", "1"], ["2", "2"], ["4", "4"], ["8", "8"]], "4", () => solve());
  const fine = bar.slider("Whole numbers that make a 1", { min: 2, max: 30, value: 8, format: (v) => (2 ** v).toLocaleString("en-US") }, () => (view.dirty = true));
  const shares = Float64Array.from(SHARES);
  let race = [];

  function solve() {
    race = Array.from(addInARace(shares, Number(together.value)));
    steps.setMax(race.length);
    view.dirty = true;
  }

  function draw() {
    const c = view.context;
    const { step } = steps;
    const group = Number(together.value);
    const count = step * group;
    const whole = 2 ** fine.value;
    const right = SHARES.slice(0, count).reduce((a, b) => a + b, 0);
    const lost = step ? race[step - 1] : 0;
    const node = addWhole(shares.subarray(0, count), whole);
    const back = node / whole;

    const columns = view.width > 620 ? 16 : 8;
    const w = Math.min(62, (view.width - 16) / columns);
    const left = (view.width - w * columns) / 2;
    const lines = SHARES.length / columns;
    const bars = 24 + lines * 62;
    setHeight(view, bars + 3 * 40 + 6);
    view.clear();
    letters(c, "What each worker adds, and the same as a whole number", left + 2, 10, { align: "left", size: 12, color: colors.muted });
    SHARES.forEach((share, i) => {
      const [x, y] = [left + (i % columns) * w, 24 + Math.floor(i / columns) * 62];
      const now = i >= count - group && i < count;
      const wins = i % group === group - 1;
      const tone = i >= count ? colors.line : wins ? colors.s3 : colors.s2;
      box(c, x + 2, y, w - 4, 50, { fill: i < count ? fade(tone, 0.2) : null, stroke: now ? colors.s1 : tone, line: now ? 3 : 1.5 });
      letters(c, share.toFixed(2), x + w / 2, y + 15, { size: Math.min(14, 0.32 * w) });
      const text = Math.round(share * whole);
      letters(c, text > 999999 ? `${digits(text / 1e6, 3)} M` : text, x + w / 2, y + 35, { size: Math.min(12, 0.27 * w), color: colors.muted });
    });

    const total = SHARES.reduce((a, b) => a + b, 0);
    const name = view.width > 620 ? 190 : 104;
    const wide = view.width - 2 * left - name;
    [["Right sum", right, colors.muted], ["Without order", lost, colors.s2], ["Whole numbers", back, colors.s3]].forEach(([words, value, tone], i) => {
      const y = bars + i * 40;
      letters(c, words, left + 2, y + 14, { align: "left", size: 13 });
      box(c, left + name, y, wide, 28, { stroke: colors.line });
      box(c, left + name, y, wide * Math.max(0, Math.min(1, value / total)), 28, { fill: fade(tone, 0.55) });
      letters(c, digits(value, 6), left + name + 10, y + 14, { align: "left", size: 13 });
    });
    numbers.set({ right: digits(right, 6), race: digits(lost, 6), whole: node.toLocaleString("en-US"), back: digits(back, 6), error: digits(Math.abs(back - right), 2) });
    say(words({ step, group, over: Math.abs(back - right) > 0.5 && fine.value > 20 }));
  }

  function words({ step, group, over }) {
    if (over) return "Too fine: the sum does not fit into 32 bits any more. Where the numbers end, it starts again at the other end, far below zero.";
    if (!step) return "All of these workers want to add their share to the same node. The node starts with 0.";
    if (group === 1) return "One after the other, nothing gets lost. But this is what a graphics card is bad at.";
    if (step < race.length) return `${group} workers read the same old sum, each adds its share, and all of them write. Only the last one to write counts. The whole numbers have a special plus that nobody can interrupt.`;
    return `Without order, ${SHARES.length - race.length} of ${SHARES.length} shares are lost. The whole numbers lose none, only what is smaller than one part. Drag the slider to make the parts finer.`;
  }

  solve();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
