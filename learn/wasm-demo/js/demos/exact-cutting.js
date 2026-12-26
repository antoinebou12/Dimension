// The same chain of cuts, once with the exact kernel and once with `CsgCut`.

import { View, colors } from "../view.js";
import { Solids, solid } from "../solids.js";
import { caption, choice, controls, digits, h, player, readouts, stage } from "../ui.js";
import { cross, dot, normalize, sub } from "../math.js";
import { count, unpack } from "../mesh.js";

const CHAINS = [["turning", "Turning cube"], ["flush", "Flush tool"], ["glue", "Cut and glue"], ["slices", "Slices"]];
const NOTES = {
  turning: "A cube turns while it moves around the block, and each step cuts it out again. Both kernels stay closed. The volume of CsgCut is off by a few millionths, because it moves the tool a little.",
  flush: "The top of the tool is in the same plane as the top of the block, and the tool turns a little for each cut. The exact kernel sees one plane.",
  glue: "Each step cuts a cube out of the block and glues the same piece back in. After every step, the block must be whole again, with a volume of 8.",
  slices: "Sixteen slices, each one an eighth wide. Together they take the whole block away.",
};

/** A mesh for `Solids`, with all its triangles as lines if `wire` is on. */
function look({ points, triangles }, wire) {
  const flat = (t) => {
    const n = normalize(cross(sub(t[1], t[0]), sub(t[2], t[0])));
    return n.some((v) => Math.abs(v) > 0.999999) && Math.abs(Math.abs(dot(n, t[0])) - 1) < 1e-5;
  };
  // Everything that was not on the outside of the block is a cut face.
  const mesh = solid(points, triangles, (t) => !flat(t));
  if (wire) {
    const lines = [];
    for (let i = 0; i < triangles.length; i += 3) {
      for (let k = 0; k < 3; k++) {
        const [a, b] = [triangles[i + k], triangles[i + ((k + 1) % 3)]];
        if (a < b) lines.push(...points[a], ...points[b]);
      }
    }
    mesh.lines = new Float32Array(lines);
  }
  return mesh;
}

export function mount(root, { ExactChain }) {
  const kind = choice(root, "Chain", CHAINS, "turning", () => restart());
  const pair = h("div", { class: "pair triple" });
  root.append(pair);
  const sides = [["exact", "Exact kernel"], ["rounded", "CsgCut, with rounded corners"]].map(([id, title]) => {
    const box = h("div", {}, h("h3", {}, title));
    pair.append(box);
    const view = new View(stage(box, `A block after some cuts with ${title}`), { target: [0, -0.03, 0], fit: [1.95, 1.8], yaw: 0.55, pitch: 0.6 });
    const numbers = readouts(box, {
      [`${id}-triangles`]: "Triangles", [`${id}-open`]: "Open edges",
      [`${id}-volume`]: "Volume", [`${id}-time`]: "Time for this step",
    });
    return { id, view, numbers, solids: new Solids(view), shown: null };
  });
  const steps = player(root, { label: "Cut", interval: 0.35, onChange: () => show() });
  const say = caption(root);
  const bar = controls(root);
  const wire = bar.toggle("Show the triangles", true, () => {
    for (const side of sides) for (const state of side.states) forget(side, state);
    show();
  });
  const ghost = bar.toggle("Show the next tool", true, () => show());
  const more = readouts(root, { off: "CsgCut is off by", bits: "Longest number in a corner" });

  let chain = null;
  let tools = [];
  let dirty = true;

  function forget(side, state) {
    if (state.look) side.solids.free(state.look);
    state.look = null;
  }

  function restart() {
    for (const side of sides) {
      for (const state of side.states ?? []) forget(side, state);
      for (const tool of tools) side.solids.free(tool[side.id]);
      side.states = [];
    }
    chain?.free();
    chain = new ExactChain(kind.value);
    tools = Array.from({ length: chain.steps }, (_, i) => {
      const { points, triangles } = unpack(chain.tool(i));
      return { exact: solid(points, triangles), rounded: solid(points, triangles) };
    });
    remember(0, 0);
    steps.restart();
    steps.setMax(chain.steps);
  }

  /** Both meshes after a cut, with everything that the page shows about them. */
  function remember(exactTime, roundedTime) {
    const [exact, rounded] = sides;
    exact.states.push({ ...unpack(chain.exactMesh()), volume: chain.exactVolume, time: exactTime, bits: chain.longestNumber });
    rounded.states.push({ ...unpack(chain.roundedMesh()), volume: chain.roundedVolume, time: roundedTime, problem: chain.problem });
  }

  function cut() {
    const start = performance.now();
    chain.cutExact();
    const middle = performance.now();
    chain.cutRounded();
    remember(middle - start, performance.now() - middle);
  }

  function show() {
    if (!chain) return;
    while (sides[0].states.length <= steps.step) cut();
    const [exact, rounded] = sides.map((side) => side.states[steps.step]);
    const stopped = sides[1].states.findIndex((state) => state.problem);
    for (const side of sides) {
      const state = side.states[steps.step];
      side.numbers.set({
        [`${side.id}-triangles`]: count(state.triangles.length / 3),
        [`${side.id}-open`]: state.open,
        [`${side.id}-volume`]: state.volume.toFixed(7),
        [`${side.id}-time`]: state.problem ? "stopped" : steps.step ? `${digits(state.time, 2)} ms` : "–",
      });
    }
    const off = Math.abs(rounded.volume - exact.volume);
    more.set({
      off: rounded.problem ? "–" : off < 1e-12 ? "0" : off.toExponential(1),
      bits: exact.bits ? `${exact.bits} bits` : "–",
    });
    say(rounded.problem
      ? rounded.problem.startsWith("too many")
        ? `CsgCut moves the tool by a millionth, so each cut leaves thin strips, and the next cut divides them again. Cut ${stopped} would give more than 3000 triangles, so this page stops CsgCut there.`
        : `CsgCut found no clean cut in step ${stopped} and gave back an error. Its picture stays at the step before.`
      : kind.value === "slices" && steps.step === chain.steps
        ? `Nothing is left of the exact block. CsgCut still has ${count(rounded.triangles.length / 3)} triangles around almost no volume, as very thin skins.`
        : NOTES[kind.value]);
    dirty = true;
  }

  function draw() {
    const moved = sides.find((side) => side.view.dirty);
    if (moved) for (const { view } of sides) Object.assign(view, { yaw: moved.view.yaw, pitch: moved.view.pitch });
    for (const { id, view, solids, states } of sides) {
      const state = states[steps.step];
      if (state.triangles.length) state.look ??= look(state, wire.checked);
      view.clear();
      const items = state.look ? [{ mesh: state.look, color: colors.s1, core: colors.s2 }] : [];
      solids.draw(items);
      const tool = tools[steps.step];
      if (tool && ghost.checked && !state.problem) {
        const { lines } = tool[id];
        for (let i = 0; i < lines.length; i += 6) view.line([...lines.subarray(i, i + 3)], [...lines.subarray(i + 3, i + 6)], colors.ink, 1.5, { lift: 100 });
      }
      view.flush();
      view.dirty = false;
    }
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || sides.some((side) => side.view.dirty)) draw();
      dirty = false;
    },
  };
}
