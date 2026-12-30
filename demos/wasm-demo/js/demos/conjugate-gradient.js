// A stretched bowl: walking downhill zigzags, and conjugate gradient needs two steps.

import { colors, draggable, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { Ground } from "../ground.js";
import { Bowl, drawBowl, note, times } from "../bowl.js";
import { caption, controls, digits, legend, player, readouts } from "../ui.js";

const STEPS = 12;
/** The goal counts as reached when this part of the height is left. */
const LOW = 1e-4;
const FIT = [4.2, 3];

export function mount(root, { bowlSearch }) {
  const view = new Ground(root, "A stretched bowl, with the zigzag of the walk downhill and the two steps of conjugate gradient", { fit: FIT, yaw: 0.2, pitch: 1.1, tall: 0.55 });
  legend(root, [["s2", "Always straight downhill"], ["s1", "Conjugate gradient"], ["s3", "Its second direction"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.9, onChange: () => explain() });
  const row = controls(root);
  const stretch = row.slider("How stretched the bowl is", { min: 1, max: 40, value: 12 }, () => change());
  const tilt = row.slider("Turned by", { min: 0, max: 90, step: 5, value: 25, format: (v) => `${v}°` }, () => change());
  const round = row.toggle("Stretch the picture until the bowl is round", false);
  const out = readouts(root, { downhill: "Steps downhill, until 0.01% of the height is left", conjugate: "Steps of conjugate gradient", keep: "Part of the first direction that the second one keeps" });

  // From here, the slope is about the same along both axes of the bowl, and the zigzag is at its worst.
  let start = [-3.2, -1.63];
  let bowl = null;
  let ways = [];
  let second = null;
  /** 0 shows the bowl as it is, and 1 shows it round. */
  let roundness = 0;

  function change() {
    bowl = new Bowl(stretch.value, tilt.value, [0.6, -0.3]);
    const search = (conjugate, count) => groups(bowlSearch(bowl.table, bowl.goal, start, conjugate, count), 2);
    ways = [search(false, STEPS), search(true, STEPS)];
    const goal = LOW * bowl.height(start);
    const reached = (way) => way.findIndex((p) => bowl.height(p) <= goal);
    out.set({ downhill: String(reached(search(false, 3000))), conjugate: String(reached(ways[1])) });

    // The second direction is the slope downhill plus a part of the first direction.
    const downhill = ([x, y]) => times(bowl.table, [x, y]).map((v, k) => bowl.goal[k] - v);
    const [a, b, c] = ways[1];
    const [first, slope] = [downhill(a), downhill(b)];
    const size = ([x, y]) => x * x + y * y;
    const keep = size(first) > 0 ? size(slope) / size(first) : 0;
    const whole = [slope[0] + keep * first[0], slope[1] + keep * first[1]];
    const length = size(whole) > 0 ? Math.sqrt(size([c[0] - b[0], c[1] - b[1]]) / size(whole)) : 0;
    second = { at: b, slope: slope.map((v) => v * length), kept: first.map((v) => v * keep * length) };
    out.set({ keep: digits(keep, 2) });
    steps.setMax(STEPS, Math.min(steps.step, STEPS));
    explain();
  }

  function explain() {
    view.dirty = true;
    if (!bowl) return;
    const step = steps.step;
    if (stretch.value === 1) say("This bowl is round, so straight downhill goes to the bottom, and both need one step.");
    else if (step === 0) say("Both walks start at the same place. Drag it to another one.");
    else if (step === 1) say("The first step is the same: straight downhill, to the lowest point on the line. The green arrow is the next direction. It adds a part of the old direction to the slope.");
    else if (step === 2) say("The second step of conjugate gradient ends at the bottom. The walk downhill has turned by 90° and has most of its way left.");
    else say("Each step downhill is at a right angle to the last one, so the walk repeats the same two directions and spoils a part of its own work each time.");
  }

  function draw() {
    // In the round picture, the start stays inside of the stage.
    const away = [start[0] - bowl.bottom[0], start[1] - bowl.bottom[1]];
    const far = times(bowl.root, away);
    const limit = Math.min(1, 2.5 / Math.abs(far[1] || 1), 3.4 / Math.abs(far[0] || 1));
    const table = bowl.root.map((v, i) => roundness * limit * v + (1 - roundness) * (i % 3 === 0 ? 1 : 0));
    const place = ([x, y]) => {
      const [px, py] = times(table, [x - bowl.bottom[0], y - bowl.bottom[1]]);
      return [px + (1 - roundness) * bowl.bottom[0], py + (1 - roundness) * bowl.bottom[1], 0];
    };
    const [a, b, c, d] = table;
    const back = ([px, py]) => {
      const [x, y] = [px, py].map((v, i) => v - (1 - roundness) * bowl.bottom[i]);
      return [bowl.bottom[0] + (d * x - b * y) / (a * d - b * c), bowl.bottom[1] + (a * y - c * x) / (a * d - b * c)];
    };

    view.clear();
    drawBowl(view, (p) => bowl.height(p), bowl.bottom, 1.35 * bowl.height(start), { place, back });
    const shown = steps.step;
    [["s2", 0], ["s1", 1]].forEach(([color, k]) => {
      const points = ways[k].slice(0, shown + 1).map(place);
      strokePath(view, points, colors[color], k ? 3.5 : 2.5, { lift: 1 + k });
      points.slice(1).forEach((p) => view.dot(p, 4, colors[color], { lift: 3 + k }));
    });
    if (shown === 1 && stretch.value > 1) {
      const { at, slope, kept } = second;
      const corner = [at[0] + slope[0], at[1] + slope[1]];
      const end = [corner[0] + kept[0], corner[1] + kept[1]];
      const arrow = (from, to, color, width) => {
        const [a, b] = [place(from), place(to)];
        view.arrow(a, [b[0] - a[0], b[1] - a[1], 0], color, width, 6);
      };
      arrow(at, corner, fade(colors.s2, 0.75), 2);
      arrow(corner, end, fade(colors.s1, 0.75), 2);
      arrow(at, end, colors.s3, 3);
      note(view, place(corner), "slope + a part of the old direction", { dx: 10, dy: 16, color: colors.muted, lift: 9 });
    }
    view.dot(place(bowl.bottom), 5, colors.ink, { lift: 8 });
    note(view, place(bowl.bottom), "Bottom", { dx: 10, dy: 18, lift: 9 });
    view.dot(place(start), 7, colors.ink, { lift: 10 });
    view.flush();
  }

  draggable(view, () => (roundness > 0 ? [] : [{
    at: [...start, 0],
    move([x, y]) {
      const clamp = (v, most) => Math.max(-most, Math.min(most, v));
      start = [clamp(x, FIT[0] - 0.2), clamp(y, FIT[1] - 0.2)];
      change();
    },
  }]));

  change();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      const goal = round.checked ? 1 : 0;
      if (roundness !== goal) {
        roundness = goal > roundness ? Math.min(goal, roundness + 1.4 * dt) : Math.max(goal, roundness - 1.4 * dt);
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
