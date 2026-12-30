// A corridor with a goal at its end. Each episode leaves a line below it, and the values grow from the goal
// back to the start, one cell per episode.

import { View, colors, fade, mix } from "../view.js";
import { box, letters, setHeight } from "../flat.js";
import { WAYS, drawAgent, signed, worth } from "../reward-map.js";
import { caption, h, player, readouts, stage } from "../ui.js";

const PICTURE = "S......G";
const [CELLS, GOAL] = [7, 7];
/** Learning rate, discount and share of random steps. Nobody has to explore here, there is one goal. */
const SETTINGS = [0.5, 0.9, 0];
const [SEED, EPISODES] = [5, 16];
const NUMBERS = 9;

export function mount(root, { RewardWalk, qLearningUpdates }) {
  const view = new View(stage(root, "A corridor of seven cells and a goal. Below it, one line for each episode shows the best number of every cell", "q-corridor"), { flat: true });
  const steps = player(root, { label: "Episode", interval: 0.7, onChange: (step) => show(step) });
  const say = caption(root);
  const out = readouts(root, { known: "Cells that know something", steps: "Steps of this episode" });

  const world = new RewardWalk(PICTURE, 1);
  const best = (values, cell) => Math.max(...values.slice(4 * cell, 4 * cell + 4));
  const truth = world.exact(SETTINGS[1], 0);
  const exact = Array.from({ length: CELLS }, (_, cell) => best(truth, cell));
  world.free();

  // Each episode as a list of [cell, action, best numbers of all cells after the step].
  const episodes = [[]];
  {
    const flat = qLearningUpdates(PICTURE, SEED, EPISODES, ...SETTINGS);
    const values = new Array(4 * (CELLS + 1)).fill(0);
    let steps = [];
    for (let i = 0; i < flat.length; i += NUMBERS) {
      const [cell, action, , , next] = flat.slice(i, i + NUMBERS);
      values[4 * cell + action] = flat[i + 8];
      steps.push([cell, action, Array.from({ length: CELLS }, (_, one) => best(values, one))]);
      if (next >= 0) continue;
      episodes.push(steps);
      steps = [];
    }
  }
  /** Two digits after the point, and three for the first small news. */
  const short = (value) => signed(value, Math.abs(value) < 0.005 ? 3 : 2);
  const after = (episode) => episodes[episode].at(-1)?.[2] ?? new Array(CELLS).fill(0);
  let now = 0;
  /** How much of the episode has been walked, from 0 to 1. */
  let walked = 1;
  let dirty = true;
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

  function show(step) {
    now = step;
    walked = calm || !step ? 1 : 0;
    dirty = true;
  }

  function sentence(count, known) {
    if (!now) return "Seven cells, and all numbers are zero. The robot does not know that there is a goal on the right. Press Play.";
    if (walked < 1) return known ? "Where the robot has numbers, it goes straight. Where it has none, it stumbles around." : "The robot stumbles around until it finds the goal by accident.";
    if (now === 1) return `After ${count} steps, it found the goal by accident. Only the last step brought a reward, so only cell 7 has learned something.`;
    if (known < CELLS || after(now - 1)[0] === 0)
      return `When the robot stepped from cell ${CELLS - now + 1} into cell ${CELLS - now + 2}, that cell had a number already. So now cell ${CELLS - now + 1} has one, too.`;
    return `Every cell knows the way now, and the robot takes ${count} steps instead of ${episodes[1].length}. More visits bring the numbers closer to the last line.`;
  }

  function draw() {
    const c = view.context;
    const small = view.width < 560;
    const [left, right] = small ? [30, 42] : [96, 92];
    const wide = Math.floor((view.width - left - right) / (CELLS + 1));
    const high = Math.min(wide, 88);
    const line = 24;
    const top = 26;
    const first = top + high + 34;
    setHeight(view, first + (EPISODES + 1) * line + 22);
    view.clear();
    const x = (cell) => left + cell * wide;
    const trace = episodes[now];
    const index = Math.min(trace.length - 1, Math.floor(walked * trace.length));
    const [place, way, values] = trace[index] ?? [0, 1, after(0)];
    const done = walked >= 1;

    // The corridor.
    const size = small ? 11 : 13;
    for (let cell = 0; cell <= CELLS; cell++) {
      const goal = cell === GOAL;
      const value = goal ? 0 : values[cell];
      c.fillStyle = goal ? mix(colors.stage, colors.good, 0.22) : value ? worth(value) : colors.stage;
      c.fillRect(x(cell), top, wide, high);
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.strokeRect(x(cell) + 0.5, top + 0.5, wide - 1, high - 1);
      letters(c, goal ? "Goal" : small ? String(cell + 1) : `Cell ${cell + 1}`, x(cell) + wide / 2, top - 12, { size, weight: 400, color: colors.muted });
      if (goal) letters(c, "+1", x(cell) + wide / 2, top + 0.28 * high, { size: Math.min(20, 0.36 * wide) });
    }
    const beside = done && now ? place + WAYS[way][0] : place;
    drawAgent(c, [x(beside) + wide / 2, top + high * (beside === GOAL ? 0.72 : 0.5)], Math.min(wide, high) * (beside === GOAL ? 0.6 : 0.95), { way: now ? way : 1 });

    // One line for each episode.
    const row = (y, numbers, { strong = () => false, faint = false } = {}) => numbers.forEach((value, cell) => {
      box(c, x(cell) + 1.5, y + 1.5, wide - 3, line - 3, { fill: value ? worth(value) : fade(colors.ink, 0.04), stroke: strong(cell) ? colors.s2 : undefined, line: 2.5, radius: 3 });
      const text = value ? short(value) : "0";
      letters(c, small ? text.replace(/^0\./, ".") : text, x(cell) + wide / 2, y + line / 2, { size: small ? 11 : 12.5, weight: strong(cell) ? 700 : 500, color: value && !faint ? colors.ink : colors.muted });
    });
    letters(c, small ? "" : "After episode", left - 10, first - 12, { size: 12, align: "right", weight: 400, color: colors.muted });
    letters(c, "Steps", x(GOAL + 1) + (small ? 4 : 14), first - 12, { size: 12, align: "left", weight: 400, color: colors.muted });
    letters(c, small ? "Best number of each cell" : "The best number of each cell", x(0), first - 12, { size: 12, align: "left", weight: 400, color: colors.muted });
    for (let episode = 1; episode <= now; episode++) {
      const y = first + (episode - 1) * line;
      const last = episode === now;
      const old = after(episode - 1);
      row(y, last ? values : after(episode), { strong: (cell) => !old[cell] && !!(last ? values : after(episode))[cell] });
      letters(c, String(episode), left - 10, y + line / 2, { size: 12.5, align: "right", color: last ? colors.ink : colors.muted });
      letters(c, String(last ? index + 1 : episodes[episode].length), x(GOAL + 1) + (small ? 4 : 14), y + line / 2, { size: 12.5, align: "left", weight: 500, color: last ? colors.ink : colors.muted });
    }
    const y = first + EPISODES * line + 12;
    row(y, exact);
    letters(c, small ? "True" : "True value", left - (small ? 2 : 10), y + line / 2, { size: small ? 11 : 12.5, align: "right" });

    const known = values.filter(Boolean).length;
    out.set({ known: `${known} of ${CELLS}`, steps: now ? index + 1 : "–" });
    say(sentence(trace.length, known));
  }

  steps.setMax(EPISODES);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (walked < 1) {
        // A long episode runs faster, so that nobody has to wait.
        walked = Math.min(1, walked + dt / Math.min(3, Math.max(0.7, 0.09 * episodes[now].length)));
        dirty = true;
      } else steps.tick(dt);
      if (dirty || view.dirty) {
        view.dirty = dirty = false;
        draw();
      }
    },
  };
}
