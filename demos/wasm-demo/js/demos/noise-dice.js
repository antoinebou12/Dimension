// Pink noise from five dice. Never more than one of them rolls at a time.

import { colors, fade, mix } from "../view.js";
import { box, letters, sheet, stroke } from "../flat.js";
import { caption, controls, player, readouts } from "../ui.js";

const DICE = 5;
const STEPS = 32;
const NAMES = ["first", "second", "third", "fourth", "fifth"];

export function mount(root, { noiseDice }) {
  const view = sheet(root, "Five rows with what each die shows at each step, and below them the sum", "tall");
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.45, onChange: () => (view.dirty = true) });
  const row = controls(root);
  row.button("Other dice", () => {
    seed += 1;
    load();
  });
  const out = readouts(root, { sum: "Sum", rolls: "Rolls so far", all: "Rolls if all dice rolled each time" });
  let seed = 3;
  let table = [];

  function load() {
    const flat = noiseDice(DICE, STEPS, seed);
    table = Array.from({ length: STEPS }, (_, i) => {
      const faces = Array.from(flat.slice((DICE + 1) * i, (DICE + 1) * i + DICE));
      return { faces, rolled: flat[(DICE + 1) * i + DICE], sum: faces.reduce((a, b) => a + b, 0) };
    });
    steps.setMax(STEPS - 1);
    view.dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    const now = steps.step;
    view.clear();
    const [left, right, top] = [width < 500 ? 12 : 104, width - 12, 12];
    const cell = (right - left) / STEPS;
    const high = Math.min(38, (0.56 * height) / DICE);
    for (let die = 0; die < DICE; die++) {
      const y = top + die * high;
      if (left > 50) letters(c, `Every ${2 ** (die + 1)} steps`, left - 10, y + high / 2 - 2, { align: "right", size: 12, weight: 400, color: colors["ink-2"] });
      let start = 0;
      for (let i = 1; i <= STEPS; i++) {
        if (i < STEPS && table[i].rolled !== die) continue;
        const face = table[start].faces[die];
        const seen = start <= now;
        const active = seen && now < i;
        const x = left + start * cell;
        const fill = mix(colors.stage, colors.s1, 0.12 + 0.13 * face);
        box(c, x + 1, y, (i - start) * cell - 2, high - 5, { fill: seen ? fill : mix(colors.stage, colors.line, 0.5), stroke: active ? colors.s2 : undefined, line: 2.5 });
        if (seen) letters(c, String(face), x + ((i - start) * cell) / 2, y + (high - 5) / 2, { size: 13, color: face > 3 ? colors.stage : colors.ink });
        start = i;
      }
    }
    // The sum of the column above.
    const [low, upper] = [height - 26, top + DICE * high + 34];
    const y = (sum) => low - ((sum - DICE) / (5 * DICE)) * (low - upper);
    letters(c, "Sum of all dice", left, upper - 16, { align: "left", size: 12, color: colors["ink-2"] });
    for (const mark of [DICE, 3.5 * DICE, 6 * DICE]) {
      stroke(c, [[left, y(mark)], [right, y(mark)]], colors.line, 1);
      if (left > 50) letters(c, String(mark), left - 10, y(mark), { align: "right", size: 12, weight: 400, color: colors["ink-2"] });
    }
    const line = table.slice(0, now + 1).flatMap(({ sum }, i) => [[left + i * cell, y(sum)], [left + (i + 1) * cell, y(sum)]]);
    stroke(c, line, colors.s2, 3);
    box(c, left + now * cell, top - 4, cell, height - top - 14, { stroke: fade(colors.ink, 0.45), line: 1.2 });
    const { rolled, sum } = table[now];
    const rolls = table.slice(1, now + 1).filter((step) => step.rolled >= 0).length;
    out.set({ sum, rolls, all: now * DICE });
    if (now === 0) say("At the start, all five dice have rolled once.");
    else say(`Step ${now}: the ${NAMES[rolled]} die rolls and shows ${table[now].faces[rolled]}. All others stay, and the sum goes from ${table[now - 1].sum} to ${sum}.`);
  }

  load();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
