// Two miners who hear of each other too late, and the chain with the most work that wins.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { box, cross, disc, groups, segment, write } from "../networks.js";

/** Steps of the player in the average time between two blocks. */
const STEPS = 40;
/** The player shows this many times the average time between two blocks. */
const LENGTH = 40;
/** The long measurement. */
const LONG = 4000;
const NAMES = ["Miner 1", "Miner 2"];

export function mount(root, { ForkRace }) {
  const canvas = stage(root, "The blocks of two miners over time, one line for each. News of a block travels from line to line");
  legend(root, [["s1", "Block of miner 1"], ["s2", "Block of miner 2"], ["muted", "News on its way"], ["bad", "Lost block"]]);
  const steps = player(root, { label: "Time", interval: 0.02, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const delay = bar.slider("Delay of the news, in parts of the time between blocks", { min: 0, max: 100, step: 5, value: 40, format: (v) => `${v}%` }, () => run());
  const share = bar.slider("Power of miner 1", { min: 10, max: 90, step: 5, value: 50, format: (v) => `${v}%` }, () => run());
  bar.button("Other luck", () => {
    seed += 1;
    steps.restart();
    run();
  });
  const numbers = readouts(root, { found: "Blocks found", height: "Length of the chain", lost: "Lost blocks", long: `Lost, out of about ${LONG.toLocaleString("en")} blocks` });

  const view = new View(canvas, { flat: true });
  let seed = 3;
  let blocks = [];
  let chains = [];
  let dirty = true;

  const read = (race) => groups(race.blocks(), 4).map(([miner, time, parent, height]) => ({ miner, time, parent, height }));

  function run() {
    const shares = Float64Array.of(share.value / 100, 1 - share.value / 100);
    const race = new ForkRace(shares, 1, delay.value / 100, seed);
    chains = [];
    for (let i = 0; i <= LENGTH * STEPS; i++) {
      race.runUntil(i / STEPS);
      chains.push([0, 1].map((miner) => new Set(race.valid(miner))));
    }
    blocks = read(race);
    race.free();
    const long = new ForkRace(shares, 1, delay.value / 100, 7);
    long.runUntil(LONG);
    const total = long.blocks().length / 4 - 1;
    const lost = total + 1 - long.valid(0).length;
    long.free();
    numbers.set({ long: `${((100 * lost) / total).toFixed(1)}%` });
    steps.setMax(LENGTH * STEPS);
    show();
  }

  const now = () => steps.step / STEPS;
  /** Valid for both, for one of them, or for nobody. */
  const votes = (i) => chains[steps.step].filter((chain) => chain.has(i)).length;

  function show() {
    dirty = true;
    if (!chains.length) return;
    const time = now();
    const seen = blocks.filter((b) => b.time <= time);
    const [a, b] = chains[steps.step];
    const height = Math.min(a.size, b.size) - 1;
    const lost = seen.filter((_, i) => votes(i) === 0).length;
    numbers.set({ found: seen.length - 1, height, lost });
    const [tipA, tipB] = [a, b].map((chain) => Math.max(...chain));
    if (seen.length === 1) say("Both miners look for the first block after block 0. The number in a box says how many blocks come before it.");
    else if (!a.has(tipB) && !b.has(tipA)) say(`A fork: there are two blocks with the number ${Math.min(blocks[tipA].height, blocks[tipB].height)}. Each miner goes on with the one it saw first.`);
    else if (tipA !== tipB) say(`Miner ${blocks[Math.max(tipA, tipB)].miner + 1} found block ${blocks[Math.max(tipA, tipB)].height}. The other one still works on an old block, because the news is on its way.`);
    else say(lost ? "Both agree on one chain. A lost block was correct, but the other side had more work." : "Both agree on one chain.");
  }

  function draw() {
    const c = view.context;
    const time = now();
    const perBlock = Math.max(74, view.width / 11);
    const from = Math.max(-0.25, time - (0.82 * view.width) / perBlock);
    const x = (t) => (t - from) * perBlock;
    const lanes = [0.3 * view.height, 0.74 * view.height];
    const y = (block) => (block.miner < 0 ? (lanes[0] + lanes[1]) / 2 : lanes[block.miner]);
    view.clear();
    lanes.forEach((lane, i) => {
      segment(c, 0, lane, view.width, lane, colors.line, 2);
      write(c, NAMES[i], 10, i ? lane + 42 : lane - 42, { size: 13, align: "left", color: colors[["s1", "s2"][i]] });
    });
    const seen = blocks.filter((b) => b.time <= time);
    // News between the lines.
    for (const block of seen) {
      if (block.miner < 0 || x(block.time + 1) < 0) continue;
      const length = delay.value / 100;
      const part = length ? Math.min(1, (time - block.time) / length) : 1;
      const [y0, y1] = [lanes[block.miner], lanes[1 - block.miner]];
      const [px, py] = [x(block.time + part * length), y0 + part * (y1 - y0)];
      segment(c, x(block.time), y0, px, py, fade(colors.muted, 0.6), 1.5, [4, 5]);
      if (part < 1) disc(c, px, py, 5, colors.muted);
    }
    // Links go back to the block before.
    seen.forEach((block, i) => {
      if (!i || x(block.time) < -20) return;
      const before = blocks[block.parent];
      const color = votes(i) === 0 ? colors.bad : colors.ink;
      const [x0, x1, y0, y1] = [x(before.time), x(block.time), y(before), y(block)];
      c.beginPath();
      c.moveTo(x1, y1);
      // Blocks on the same line get a small bow, so that the link stays visible.
      const bend = y0 === y1 ? (block.miner ? 34 : -34) : 0;
      c.quadraticCurveTo((x0 + x1) / 2, (y0 + y1) / 2 + bend, x0, y0);
      c.strokeStyle = votes(i) === 0 ? fade(color, 0.6) : color;
      c.lineWidth = votes(i) === 2 ? 3 : 1.8;
      c.stroke();
    });
    seen.forEach((block, i) => {
      const [px, py] = [x(block.time), y(block)];
      if (px < -20) return;
      const color = block.miner < 0 ? colors.muted : colors[["s1", "s2"][block.miner]];
      const lost = votes(i) === 0;
      box(c, px - 14, py - 14, 28, 28, { fill: colors.stage, radius: 5 });
      box(c, px - 14, py - 14, 28, 28, { fill: lost ? fade(color, 0.2) : color, stroke: lost ? colors.bad : colors.stage, width: 2, radius: 5 });
      write(c, String(block.height), px, py + 0.5, { size: 13, color: lost ? colors.ink : "#ffffff" });
      if (lost) cross(c, px, py + (block.miner ? 26 : -26), 5, colors.bad);
    });
    segment(c, x(time), 12, x(time), view.height - 12, colors.muted, 1);
    write(c, "now", x(time) + 6, 18, { size: 12, align: "left", weight: 400, color: colors.muted });
  }

  run();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
