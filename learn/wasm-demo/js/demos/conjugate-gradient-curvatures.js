// A bowl with 100 unknowns: what each step leaves of the error, for each curvature of the bowl.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { lineChart } from "../chart.js";
import { caption, choice, digits, player, readouts, stage } from "../ui.js";

const COUNT = 100;
/** Below this part of the first height, the chart ends. */
const DONE = 1e-7;
const STEPS = 30;
const spread = (from, to, count) => Array.from({ length: count }, (_, i) => from + ((to - from) * i) / Math.max(1, count - 1));
const BOWLS = {
  even: ["Spread evenly", () => spread(1, 100, COUNT)],
  groups: ["Three groups", () => [...spread(9.6, 10.4, 34), ...spread(49.6, 50.4, 33), ...spread(98.6, 99.4, 33)]],
  far: ["One far away", () => [...spread(1, 6, COUNT - 1), 100]],
};

export function mount(root, { CurvatureLab }) {
  const kind = choice(root, "Curvatures", Object.entries(BOWLS).map(([id, [name]]) => [id, name]), "groups", () => change());
  const view = new View(stage(root, "The part of the error that is left, over the curvature, with a dot for each unknown"), { flat: true });
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.8, onChange: () => show() });
  const out = readouts(root, { height: "Height that is left", downhill: "Height that walking downhill leaves", most: "Largest part of an error that is left" });
  const chart = lineChart(root, { title: "Height above the bottom, as a part of the first one", x: "Steps", y: "Height", log: true, height: 230 });

  const fine = spread(0, 102, 409);
  let curvatures = [];
  let states = [];

  function change() {
    curvatures = BOWLS[kind.value][1]();
    const lab = new CurvatureLab(Float64Array.from(curvatures), 7);
    states = [];
    for (let i = 0; i <= STEPS; i++) {
      states.push({ curve: lab.leftovers(Float64Array.from(fine)), dots: lab.leftovers(Float64Array.from(curvatures)), heights: lab.heights() });
      lab.step();
    }
    lab.free();
    const line = (k) => states.map(({ heights }, i) => [i, heights[k]]).filter(([i]) => i === 0 || states[i - 1].heights[k] > DONE).map(([i, v]) => [i, Math.max(v, DONE)]);
    const series = [{ name: "Downhill", color: "s2", points: line(1) }, { name: "Conjugate", color: "s1", points: line(0) }, { name: "Promise for conjugate gradient", quiet: true, points: line(2) }];
    chart.update({ series });
    steps.setMax(STEPS, Math.min(steps.step, STEPS));
    show();
  }

  function show() {
    if (!states.length) return;
    const step = steps.step;
    const { heights, dots } = states[step];
    const share = (v) => (v < 1e-10 ? "nothing" : `${digits(100 * v, 2)}%`);
    out.set({ height: share(heights[0]), downhill: share(heights[1]), most: share(Math.max(...dots.map(Math.abs))) });
    chart.update({ marker: step });
    if (step === 0) say("Before the first step, everything is left: the curve is at 1 for each curvature.");
    else if (step === 1) say("After one step, the curve is a line. It has to start at 1, and it can cross 0 only one time.");
    else if (kind.value === "groups" && step === 3) say("Three steps, three places where the curve crosses 0: one in each group. Almost nothing is left, although there are 100 unknowns.");
    else if (kind.value === "far" && step >= 3) say("One crossing goes to the lonely curvature at 100. From then on, the others are as easy as in a bowl without it.");
    else if (kind.value === "even") say(`With ${step} crossings, the curve stays low between 1 and 100, but it has to be low everywhere. This is the hard case.`);
    else say(`After ${step} steps, the curve can cross 0 at ${step} places. Conjugate gradient chooses them so that the dots come as close to 0 as possible.`);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const { curve, dots } = states[steps.step];
    const plot = new Plot(view, { x: [0, 102], y: [-1.1, 1.1], box: [44, 24, -14, -40] });
    plot.axes({ x: "Curvature of the bowl", y: "Part of the error that is left", ys: [-1, -0.5, 0, 0.5, 1] });
    plot.stroke([[plot.left, plot.py(0)], [plot.right, plot.py(0)]], colors.muted, 1.5);
    plot.clip(() => {
      plot.line(fine.map((x, i) => [x, Math.max(-50, Math.min(50, curve[i]))]), colors.s1, 2.5);
      curvatures.forEach((x, i) => plot.stroke([[plot.px(x), plot.py(0)], [plot.px(x), plot.py(dots[i])]], fade(colors.s1, 0.35), 1));
      curvatures.forEach((x, i) => plot.dot([x, dots[i]], 3.5, colors.s3, { ring: false }));
    });
    view.flush();
  }

  change();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
