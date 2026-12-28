// A small group of pixels runs one program in step. At an `if`, some of them have to wait.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, player, readouts, stage } from "../ui.js";
import { pointer, box, letters } from "../flat.js";
import { inked, written } from "../shader-lab.js";

const [COLUMNS, ROWS] = [8, 5];
/** Lines of the example that do something, with a sentence for each. */
const LINES = [
  [5, "All pixels compute their place. The program is the same, but the place is different, so the results are, too."],
  [6, "Again, one step for all of them."],
  [8, "The question has two answers in this group. The pixels cannot go different ways, so the group goes both ways, one after the other."],
  [9, "Only pixels that said yes keep the result. The others wait."],
  [11, "Now it is the other way around. For the group, this if has cost as much as both branches together."],
  [13, "Everybody works again."],
];

export function mount(root, { PixelShader, shaderExample }) {
  const text = shaderExample("branch");
  const lines = text.trimEnd().split("\n").map((line) => h("li", {}, ...inked(line || " ")));
  let dirty = true;
  const lab = h("div", { class: "pair" });
  const [left, right] = [h("div"), h("div")];
  lab.append(left, right);
  root.append(lab);
  left.append(h("ol", { class: "code-steps code-text", "aria-label": "The program, with the running line marked" }, ...lines));
  const canvas = stage(right, "A group of 40 pixels, with the value of each one after this line", "paint");
  const steps = player(right, { label: "Step", interval: 1.2, onChange: () => (dirty = true) });
  steps.setMax(LINES.length - 1);
  const say = caption(root);
  const numbers = readouts(root, { working: "Pixels that work", waiting: "Pixels that wait", idle: "Work for nothing so far" });
  const bar = controls(root);
  const shift = bar.slider("Place of the circle", { min: -4, max: 12, step: 0.1, value: 3.2, format: (v) => `${v}` }, () => (dirty = true));
  const view = new View(canvas, { flat: true });
  const shader = new PixelShader(text, COLUMNS, ROWS);
  canvas.addEventListener("pointermove", (event) => {
    if (!event.buttons) return;
    shift.value = Math.round((10 * pointer(view, event)[0] * COLUMNS) / view.width) / 10;
    dirty = true;
  });

  function draw() {
    shader.set(0, shift.value, ROWS / 2);
    const layers = LINES.map(([line]) => {
      const values = shader.layer(line);
      return { values, kind: shader.kind };
    });
    // A line that no pixel ran is skipped by the whole group and costs nothing.
    const runs = ({ values }) => Array.from({ length: COLUMNS * ROWS }, (_, i) => !Number.isNaN(values[4 * i]));
    const working = layers.map((layer) => runs(layer).filter(Boolean).length);
    const { step } = steps;
    const { values, kind } = layers[step];
    const active = runs(layers[step]);
    lines.forEach((li, i) => li.classList.toggle("on", i + 1 === LINES[step][0]));

    view.clear();
    const c = view.context;
    const gap = 5;
    const [w, hh] = [(view.width - gap) / COLUMNS, (view.height - gap) / ROWS];
    active.forEach((on, i) => {
      const [x, y] = [gap + (i % COLUMNS) * w, gap + Math.floor(i / COLUMNS) * hh];
      const four = values.subarray(4 * i, 4 * i + 4);
      let fill = colors.stage;
      if (on && kind === "bool") fill = fade(four[0] ? colors.s2 : colors.s1, 0.3);
      else if (on && kind.startsWith("vec") && kind !== "vec2") fill = `rgb(${[0, 1, 2].map((k) => Math.round(255 * four[k])).join(" ")})`;
      else if (on) fill = fade(colors.s1, 0.16);
      box(c, x, y, w - gap, hh - gap, { fill, stroke: on ? colors.s1 : colors.line, line: on ? 2 : 1 });
      const [cx, cy] = [x + (w - gap) / 2, y + (hh - gap) / 2];
      const size = Math.min(13, w / 4.2);
      if (!on) letters(c, "waits", cx, cy, { color: colors.muted, size, weight: 400 });
      else if (kind === "bool" || kind === "float") letters(c, written(kind, four), cx, cy, { size });
      else if (kind === "vec2") written(kind, four).split("  ").forEach((v, k) => letters(c, v, cx, cy + (k - 0.5) * (size + 4), { size }));
    });
    let lost = 0;
    let done = 0;
    for (let k = 0; k <= step; k += 1) {
      if (!working[k]) continue;
      done += COLUMNS * ROWS;
      lost += COLUMNS * ROWS - working[k];
    }
    const [line, sentence] = LINES[step];
    const nobody = !working[step];
    say(`Line ${line}. ${nobody ? "No pixel of the group needs this line, so the whole group skips it." : step === 2 && !working[3] ? "All pixels give the same answer, so the group runs only one branch. This if is cheap." : sentence}`);
    numbers.set({ working: working[step], waiting: nobody ? 0 : COLUMNS * ROWS - working[step], idle: `${Math.round((100 * lost) / done)} %` });
  }

  return {
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
    redraw: () => (dirty = true),
  };
}
