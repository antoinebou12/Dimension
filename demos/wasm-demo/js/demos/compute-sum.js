// Many workers add up a row of numbers in pairs.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, player, readouts, stage } from "../ui.js";

const NUMBERS = [3, 8, 2, 5, 7, 1, 4, 9, 6, 2, 8, 3, 5, 1, 7, 4];

export function mount(root, { computeSum }) {
  const canvas = stage(root, "A row of numbers, and below it the sums of each round");
  const steps = player(root, { label: "Round", interval: 1.1, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { sum: "Sum", rounds: "Rounds in pairs", alone: "Rounds with one worker" });
  const bar = controls(root);
  const count = bar.slider("Numbers", { min: 2, max: 16, value: 16 }, () => solve());
  const view = new View(canvas, { flat: true });
  let rounds = [];
  let dirty = true;

  function solve() {
    const flat = Array.from(computeSum(Float64Array.from(NUMBERS.slice(0, count.value))));
    rounds = [];
    for (let size = count.value, at = 0; at < flat.length; at += size, size = Math.ceil(size / 2)) {
      rounds.push(flat.slice(at, at + size));
      if (size === 1) break;
    }
    steps.setMax(rounds.length - 1);
    numbers.set({ sum: rounds.at(-1)[0], rounds: rounds.length - 1, alone: count.value - 1 });
    dirty = true;
  }

  function draw() {
    const c = view.context;
    const now = steps.step;
    const w = Math.min(56, (view.width - 16) / count.value);
    const high = Math.min(34, w);
    const gap = (view.height - 40 - high) / Math.max(1, Math.max(4, rounds.length - 1));
    const left = (view.width - w * count.value) / 2;
    const at = (round, i) => [left + (i + 0.5) * w, 20 + round * gap];
    view.clear();
    c.textAlign = "center";
    c.textBaseline = "middle";
    for (let r = 1; r <= now; r++) {
      const before = rounds[r - 1].length;
      rounds[r].forEach((_, i) => {
        const [x, y] = at(r, i);
        for (const from of [i, i + rounds[r].length]) {
          if (from >= before) continue;
          const [px, py] = at(r - 1, from);
          c.beginPath();
          c.moveTo(px, py + high);
          c.lineTo(x, y);
          c.strokeStyle = r === now ? (from === i ? colors.s1 : colors.s2) : fade(colors.muted, 0.35);
          c.lineWidth = r === now ? 2 : 1.2;
          c.stroke();
        }
      });
    }
    for (let r = 0; r <= now; r++) {
      rounds[r].forEach((value, i) => {
        const [x, y] = at(r, i);
        const last = rounds.length - 1 === r;
        const color = last ? colors.good : colors.s1;
        c.fillStyle = mix(colors.stage, color, r === now ? 0.35 : 0.12);
        c.strokeStyle = r === now ? color : fade(colors.muted, 0.5);
        c.lineWidth = 1.5;
        c.fillRect(x - w / 2 + 2, y, w - 4, high);
        c.strokeRect(x - w / 2 + 2, y, w - 4, high);
        c.fillStyle = colors.ink;
        c.font = `600 ${Math.min(14, 0.62 * w)}px system-ui, sans-serif`;
        c.fillText(String(value), x, y + high / 2 + 1);
      });
    }
    c.textBaseline = "alphabetic";
    const workers = now ? Math.floor(rounds[now - 1].length / 2) : 0;
    say(!now ? "Each box is a number in the shared memory of a group."
      : `${workers === 1 ? "One worker adds the last two numbers." : `${workers} workers add a number of the second half to one of the first half, all at the same time.`} ${now === rounds.length - 1 ? "Only the sum is left." : `Then ${rounds[now].length} numbers are left, and everybody waits for the others.`}`);
  }

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
