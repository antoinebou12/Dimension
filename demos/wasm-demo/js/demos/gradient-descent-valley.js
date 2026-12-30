// A long valley with steep sides: plain descent runs in a zigzag, and momentum smooths it.

import { colors, draggable } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { Ground } from "../ground.js";
import { Relief } from "../relief.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, legend, player, readouts } from "../ui.js";

const STEPS = 80;
const MOST = 5000;
/** The goal counts as reached when this part of the height is left. */
const LOW = 1e-4;

export function mount(root, { DescentRace, descentRates, landscapePicture }) {
  const view = new Ground(root, "A long valley, with the zigzag of plain descent and the smoother way with momentum", { yaw: 0.25, wide: 3 });
  legend(root, [["s2", "Slope only"], ["s1", "With momentum"]]);
  const relief = new Relief(view, landscapePicture);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.12, onChange: () => (view.dirty = true) });
  const row = controls(root);
  const narrow = row.slider("How narrow the valley is", { min: 1, max: 100, value: 20 }, () => best());
  const rate = row.slider("Step size of both", { min: 0.002, max: 0.2, step: 0.0001, value: 0.095, format: (v) => digits(v) }, () => change());
  const keep = row.slider("Momentum keeps", { min: 0, max: 98, value: 60, format: (v) => `${v}%` }, () => change());
  row.button("Best step for the slope", () => best());
  row.button("Best step for momentum", () => {
    const [, , , heavy, kept] = descentRates(narrow.value);
    rate.value = heavy;
    keep.value = Math.round(100 * kept);
    change();
  });
  const out = readouts(root, { limit: "Limit for the slope only", plain: "Steps, slope only", heavy: "Steps with momentum" });
  const chart = lineChart(root, { title: "Height above the lowest point", x: "Steps", y: "Height", log: true, height: 220 });

  let start = [-4.4, 1.3];
  let ways = [];

  function best() {
    rate.value = descentRates(narrow.value)[1];
    change();
  }

  function change() {
    const race = new DescentRace("valley", narrow.value, ...start);
    race.add("plain", rate.value, 0);
    race.add("momentum", rate.value, keep.value / 100);
    const all = [groups(race.runners(), 4)];
    const goal = LOW * all[0][0][2];
    const arrived = [null, null];
    for (let i = 1; i <= MOST && (i <= STEPS || arrived.includes(null)); i++) {
      race.step();
      const now = groups(race.runners(), 4);
      if (i <= STEPS) all.push(now);
      now.forEach(([, , height, away], k) => {
        if (away) arrived[k] ??= "never";
        else if (height <= goal && arrived[k] === null) arrived[k] = i;
      });
    }
    race.free();
    ways = [0, 1].map((k) => all.map((now) => now[k]));
    out.set({ limit: digits(descentRates(narrow.value)[0]), plain: String(arrived[0] ?? `more than ${MOST}`), heavy: String(arrived[1] ?? `more than ${MOST}`) });
    chart.update({ series: [["Slope only", "s2"], ["With momentum", "s1"]].map(([name, color], k) => ({ name, color, points: ways[k].map(([, , height, away], i) => [i, away || height === 0 ? NaN : height]) })) });
    relief.show("valley", narrow.value);
    steps.setMax(STEPS, 0);
    const [plain, heavy] = arrived;
    if (plain === "never" && heavy === "never") say("The step is too large for both. They jump higher and higher up the sides.");
    else if (plain === "never") say("The step is above the limit for the slope alone, and it flies away. Momentum allows larger steps.");
    else if (heavy === "never") say("The step is too large with this much momentum.");
    else if (plain !== null && heavy !== null && heavy < plain) say(`Momentum needs ${heavy} steps and the slope alone ${plain}, until 0.01% of the height is left.`);
    else say("Momentum does not help with these settings. Too much of it swings around the goal for a long time.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    relief.draw();
    const now = steps.step;
    [["s2", 0], ["s1", 1]].forEach(([color, k]) => {
      const points = ways[k].slice(0, now + 1).filter(([, , , away]) => !away).map(([x, y]) => [x, y, 0]);
      strokePath(view, points, colors[color], 2.5, { lift: 1 + k });
      points.slice(0, 40).forEach((p) => view.dot(p, 3, colors[color], { lift: 3 + k }));
      view.dot(points.at(-1), 7, colors[color], { lift: 5 + k });
    });
    view.dot([0, 0, 0], 5, colors.ink, { lift: 8 });
    view.text([0, 0, 0], "Lowest point", { dx: 10, dy: 18, lift: 9 });
    view.dot([...start, 0], 7, colors.ink, { lift: 10 });
    view.flush();
  }

  draggable(view, () => [{
    at: [...start, 0],
    move: (to) => {
      start = relief.inside(to);
      change();
    },
  }]);
  best();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
