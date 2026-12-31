// Random poses of an arm fill the region that its hand can reach.

import { drawArm, partsOf, rowsOf } from "../arm-parts.js";
import { poseList, direction, up } from "../robot.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { View, colors, mix, sequential } from "../view.js";
import { mulAdd } from "../math.js";

const DEG = 180 / Math.PI;
const SIDE = 26;
const POSES = 1_500_000;
/** Milliseconds of work per frame. */
const BUDGET = 5;

const ARMS = {
  puma: { name: "Puma 560", tool: 0.12, joints: 6, target: [0, 0, 0], fit: [1.35, 1.1], size: 0.055 },
  ur5: { name: "UR5", tool: 0, joints: 6, target: [0, 0.09, 0], fit: [1.35, 1.1], size: 0.05 },
  scara: { name: "SCARA", tool: 0, joints: 4, target: [0, 0.2, 0], fit: [0.85, 0.62], size: 0.04 },
};

export function mount(root, { SerialArm, WorkspaceMap }) {
  const kind = choice(root, "Arm", Object.entries(ARMS).map(([id, { name }]) => [id, name]), "puma", () => begin());
  const view = new View(stage(root, "The region that the hand can reach, as a cloud of dots", "tall"), { yaw: 0.65, pitch: 0.3 });
  const scale = root.appendChild(h("div", { class: "reach-scale" }, h("span", {}, "one direction"), h("i"), h("span", {}, "all directions")));
  scale.setAttribute("aria-label", "Color of the dots: from how many directions the hand reaches them");
  const bar = controls(root);
  const show = bar.select("Show", [["cut", "Cut open"], ["all", "The whole region"], ["best", "Only where the hand can point anywhere"]], "cut", () => pick());
  const bend = bar.slider("The wrist bends up to", { min: 10, max: 180, step: 5, value: 100, format: (v) => `${v}°` }, () => begin());
  bar.button("Start again", () => begin());
  const say = caption(root);
  const numbers = readouts(root, { poses: "Random poses", reach: "Reachable", best: "Of it, hand can point anywhere" });

  let arm = null;
  let rows = [];
  let map = null;
  let cubes = [];
  let dots = [];
  let positions = [];
  let goal = [];
  let count = 0;
  let turn = 0;
  let dirty = true;

  function begin() {
    arm?.free();
    map?.free();
    arm = new SerialArm(kind.value);
    map = new WorkspaceMap(kind.value, bend.value / DEG, SIDE);
    rows = rowsOf(arm);
    if (rows.length === 6) Object.assign(rows[4], { low: -bend.value / DEG, high: bend.value / DEG });
    const { target, fit } = ARMS[kind.value];
    Object.assign(view, { target, fit });
    view.resize();
    bend.input.disabled = kind.value === "scara";
    count = 0;
    positions = rows.map(({ low, high }) => 0.5 * (low + high));
    goal = anywhere();
    cubes = [];
    pick();
  }

  const anywhere = () => rows.map(({ low, high }) => low + (high - low) * Math.random());

  /** Reads the cubes and leaves out those that others hide. */
  function pick() {
    const flat = map.reached();
    const size = map.size;
    cubes = [];
    for (let i = 0; i < flat.length; i += 4) cubes.push([flat[i], flat[i + 1], flat[i + 2], flat[i + 3]]);
    const wanted = ([, y, , share]) => (show.value === "best" ? share > 0.9 : show.value === "all" || y > -0.25 * size);
    const kept = cubes.filter(wanted);
    const key = (x, y, z) => Math.round(x / size + 100.25) + 256 * (Math.round(y / size + 100.25) + 256 * Math.round(z / size + 100.25));
    const known = new Set(kept.map(([x, y, z]) => key(x, y, z)));
    dots = kept.filter(([x, y, z]) => [[1, 0, 0], [0, 1, 0], [0, 0, 1]].some(([a, b, c]) =>
      !known.has(key(x + a * size, y + b * size, z + c * size)) || !known.has(key(x - a * size, y - b * size, z - c * size))));
    const volume = size ** 3;
    const best = cubes.filter((cube) => cube[3] > 0.9).length;
    numbers.set({
      poses: count.toLocaleString("en"),
      reach: `${digits(cubes.length * volume, 2)} m³`,
      best: cubes.length ? `${Math.round((100 * best) / cubes.length)}%` : "–",
    });
    if (kind.value === "scara") say("The hand of this arm always points down. That is enough to put parts on a table, and it needs only four joints.");
    else if (count < POSES) say("Each random pose of the arm marks the place of its hand, and the direction from which it came.");
    else say(best > 0.02 * cubes.length
      ? "At the edge, the hand only gets there from a few sides. In the zone further in, it can point in almost every direction, so it can turn a screw there or look around."
      : "The wrist bends too little. There is almost no place where the hand can point in every direction.");
    dirty = true;
  }

  function draw() {
    view.clear();
    const { size, tool } = ARMS[kind.value];
    const width = map.size;
    for (const [x, y, z, share] of dots) {
      const [px, py, depth, k] = view.project(up([x, y, z]));
      const r = 0.42 * width * k;
      const color = mix(sequential(0.08 + 0.92 * share), colors.stage, Math.max(0, Math.min(0.35, -0.22 * depth)));
      view.push(depth, (c) => {
        c.fillStyle = color;
        c.beginPath();
        c.arc(px, py, r, 0, 7);
        c.fill();
      });
    }
    const frames = poseList(arm.frames(positions));
    const parts = partsOf(frames, rows, positions);
    const hand = frames.at(-1);
    if (tool) parts.bones.push([up(hand), up(mulAdd(hand, direction(hand, [0, 0, 1]), tool))]);
    drawArm(view, parts, colors.s2, { size });
    view.flush();
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (count < POSES) {
        const end = performance.now() + BUDGET;
        while (performance.now() < end && count < POSES) {
          map.add(1000);
          count += 1000;
        }
        if (turn++ % 12 === 0 || count >= POSES) pick();
        // The arm shows a few of the poses.
        const far = Math.max(...positions.map((at, i) => Math.abs(goal[i] - at)));
        if (far < 0.05) goal = anywhere();
        positions = positions.map((at, i) => at + (goal[i] - at) * Math.min(1, (3.5 * dt) / Math.max(far, 0.05)));
        dirty = true;
      }
      if (!dirty && !view.dirty) return;
      draw();
      dirty = false;
      view.dirty = false;
    },
  };
}
