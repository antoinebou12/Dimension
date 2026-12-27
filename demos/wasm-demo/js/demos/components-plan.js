// A plan for tasks that wait for each other, and the ones that must not be late.

import { colors, fade, mix } from "../view.js";
import { caption, controls, digits, legend, readouts } from "../ui.js";
import { box, letters, pointer, sheet, stroke } from "../flat.js";

/** Name and days. */
const TASKS = [["Drawings", 4], ["Ground", 5], ["Walls", 8], ["Roof", 5], ["Windows", 3], ["Cables", 4], ["Plaster", 4], ["Paint", 3], ["Garden", 6]];
/** The second task waits for the first one. */
const WAITS = [[0, 1], [1, 2], [2, 3], [2, 4], [3, 5], [3, 6], [4, 6], [5, 6], [6, 7], [1, 8]];
const [ROOF, PAINT] = [3, 7];

export function mount(root, { taskPlan, taskCircle }) {
  const view = sheet(root, "One bar for each task over the days. Click a task to pick it, and change its days with the slider.", "");
  const { canvas } = view;
  const say = caption(root);
  const numbers = readouts(root, { end: "Everything is done after", hurry: "Tasks that must not be late", slack: "This task can wait" });
  const bar = controls(root);
  const picked = bar.select("Task", TASKS.map(([name], i) => [i, name]), 4, () => {
    days.value = durations[picked.value];
    dirty = true;
  });
  const days = bar.slider("Days", { min: 1, max: 15, value: TASKS[4][1] }, (v) => {
    durations[picked.value] = v;
    dirty = true;
  });
  const circle = bar.toggle("The roof waits for the paint", false, () => (dirty = true));
  legend(root, [["s2", "Must not be late"], ["s1", "Has some time left"], ["shape", "Time that is left"]]);
  const durations = TASKS.map(([, time]) => time);
  let dirty = true;

  const row = () => (view.height - 34) / TASKS.length;
  canvas.style.cursor = "pointer";
  canvas.addEventListener("pointerdown", (e) => {
    const task = Math.floor((pointer(view, e)[1] - 8) / row());
    if (task < 0 || task >= TASKS.length) return;
    picked.value = task;
    days.value = durations[task];
    dirty = true;
  });

  function draw() {
    const c = view.context;
    const waits = circle.checked ? [...WAITS, [PAINT, ROOF]] : WAITS;
    const links = Uint32Array.from(waits.flat());
    const plan = taskPlan(links, Float64Array.from(durations));
    const high = row();
    const left = 82;
    view.clear();
    const chosen = Number(picked.value);
    TASKS.forEach(([name], i) => {
      if (i === chosen) box(c, 2, 8 + i * high, view.width - 4, high, { fill: fade(colors.shape, 0.25) });
      letters(c, name, left - 10, 8 + (i + 0.5) * high, { align: "right", weight: i === chosen ? 700 : 500 });
    });
    if (!plan.length) {
      const loop = Array.from(taskCircle(TASKS.length, links));
      for (const i of loop) box(c, left, 8 + (i + 0.2) * high, 0.4 * (view.width - left), 0.6 * high, { stroke: colors.bad, line: 2 });
      letters(c, "No plan is possible", left + 0.7 * (view.width - left), view.height / 2, { color: colors.bad, size: 15 });
      numbers.set({ end: "never", hurry: "–", slack: "–" });
      say(`These tasks wait for each other in a circle: ${loop.map((i) => TASKS[i][0]).join(", ")}. None of them can be the first one. The same thing happens if two programs need each other to start.`);
      return;
    }
    const count = TASKS.length;
    const [start, slack, end] = [plan.slice(0, count), plan.slice(count, 2 * count), plan[2 * count]];
    const scale = (view.width - left - 14) / Math.max(end, 1);
    const x = (day) => left + day * scale;
    const every = scale * 5 > 34 ? 5 : 10;
    for (let day = 0; day <= end; day += every) {
      stroke(c, [[x(day), 8], [x(day), view.height - 24]], colors.line, 1);
      letters(c, String(day), x(day), view.height - 13, { color: colors.muted, size: 12, weight: 400 });
    }
    const middle = (i) => 8 + (i + 0.5) * high;
    for (const [a, b] of waits) {
      const tight = slack[a] < 1e-9 && slack[b] < 1e-9 && Math.abs(start[a] + durations[a] - start[b]) < 1e-9;
      const color = tight ? colors.s2 : fade(colors.ink, 0.35);
      const [from, to] = [x(start[a] + durations[a]), x(start[b])];
      // Down along the end of the first task, and then to the second one.
      stroke(c, [[from, middle(a)], [from + 3, middle(a)], [from + 3, middle(b)], [Math.max(to, from + 4), middle(b)]], color, tight ? 2 : 1.2);
    }
    TASKS.forEach((_, i) => {
      const hurry = slack[i] < 1e-9;
      const [top, size] = [8 + (i + 0.2) * high, 0.6 * high];
      if (!hurry) box(c, x(start[i] + durations[i]), top, slack[i] * scale, size, { fill: mix(colors.stage, colors.shape, 0.6), radius: 3 });
      box(c, x(start[i]), top, durations[i] * scale, size, { fill: hurry ? colors.s2 : colors.s1, radius: 3 });
      if (durations[i] * scale > 24) letters(c, String(durations[i]), x(start[i] + durations[i] / 2), middle(i), { color: "#ffffff", size: 12 });
    });
    const hurry = TASKS.filter((_, i) => slack[i] < 1e-9).map(([name]) => name);
    const plural = (n) => `${digits(n)} day${n === 1 ? "" : "s"}`;
    numbers.set({ end: plural(end), hurry: `${hurry.length} of ${count}`, slack: slack[chosen] < 1e-9 ? "not at all" : plural(slack[chosen]) });
    say(slack[chosen] < 1e-9
      ? `If “${TASKS[chosen][0]}” takes one day more, everything takes one day more.`
      : `“${TASKS[chosen][0]}” can take ${plural(slack[chosen])} longer, and nobody notices. After that, it holds up everything.`);
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
