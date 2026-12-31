// A solid comes apart into convex pieces: first cut by cut, and then some of them are joined again.

import { View, colors, fade, mix } from "../view.js";
import { Solids } from "../solids.js";
import { algorithm, caption, choice, controls, h, legend, player, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";
import { percent, split } from "../mesh.js";
import { NAMES, SOLIDS, look, plain, share, tone } from "../convex-pieces.js";
import { scale, sub } from "../math.js";

/** Milliseconds of computing for each picture. */
const BUDGET = 9;
const LINES = [
  [0, "put one hull around the solid", "", "start"],
  [0, "*while* a hull catches too much air", ""],
  [1, "take the hull with the most air", "", "cut"],
  [1, "try flat cuts across x, y and z", "", "cut"],
  [1, "keep the one with the smallest hulls", "", "cut"],
  [0, "*while* there are too many, or two fit", ""],
  [1, "join the pair that adds the least", "", "join"],
  [0, "go back if cutting alone was better", "", "back"],
];

export function mount(root, { ConvexLab, dentedSolid }) {
  const shape = choice(root, "Solid", NAMES, "mug", () => restart(true));
  const { left, right } = split(root);
  const canvas = stage(left, "A solid that comes apart into convex pieces", "tall");
  const view = new View(canvas, SOLIDS.mug);
  const solids = new Solids(view);
  const steps = player(left, { label: "Step", interval: 0.8, onChange: () => show() });
  const say = caption(left);
  const mark = algorithm(right, LINES);
  const numbers = readouts(right, { pieces: "Pieces", extra: "Extra volume", air: "Air in the worst piece" });
  const bar = controls(right);
  const most = bar.slider("Most pieces", { min: 1, max: 24, value: 12 }, () => restart());
  const air = bar.slider("Allowed air", { min: 0.5, max: 10, step: 0.5, value: 1, format: (v) => `${v} %` }, () => restart());
  const apart = bar.slider("Pull apart", { min: 0, max: 1, step: 0.05, value: 0.35, format: percent }, () => (view.dirty = true));
  const showAir = bar.toggle("Show the air", false, (on) => {
    keys.hidden = !on;
    view.dirty = true;
  });
  const keys = h("div", { hidden: true });
  left.append(keys);
  legend(keys, [["muted", "The solid"], ["s2", "Air in the hulls"]]);
  const chart = lineChart(root, { title: "Cutting brings the hulls closer to the solid, and joining gives little of it back", x: "Pieces", y: "Extra volume", height: 220, format: (v) => `${Math.round(v)} %` });

  let lab = null;
  let phase = "done";
  /** After a change of a slider, the picture stays at the last step. */
  let follow = false;
  let whole, looks, story, made;

  function restart(again = false) {
    lab?.free();
    for (const { mesh } of looks?.values() ?? []) solids.free(mesh);
    for (const { air } of story ?? []) if (air) solids.free(air);
    if (whole) solids.free(whole.mesh);
    const mesh = dentedSolid(shape.value);
    lab = new ConvexLab(mesh, most.value, air.value / 100, 32);
    whole = look(mesh);
    whole.mesh = plain(whole.mesh);
    [looks, story, made, phase] = [new Map(), [], 0, "cut"];
    record({ kind: "start" }, [made++]);
    if (again) {
      Object.assign(view, SOLIDS[shape.value]);
      view.resize();
      steps.restart();
    }
    follow = !again;
    while (phase !== "done" && story.length < 2) advance();
    grow();
  }

  function grow() {
    steps.setMax(story.length - 1);
    if (follow) steps.go(story.length - 1);
    if (phase === "done") follow = false;
    show();
  }

  /** Remembers the pieces of now. `tones` has a color for each place in the list. */
  function record(event, tones) {
    const ids = [...lab.ids()];
    ids.forEach((id, i) => looks.has(id) || looks.set(id, look(lab.piece(i))));
    const [volumes, caught] = [lab.volumes(), lab.air()];
    const extra = Math.max(0, volumes.reduce((a, b) => a + b, 0) / whole.volume - 1);
    const air = look(lab.airMesh()).mesh;
    story.push({ ...event, ids, tones, extra, air, worst: Math.max(...caught) / whole.volume });
  }

  function advance() {
    const tones = [...story.at(-1).tones];
    if (phase === "cut") {
      const cut = lab.cut();
      if (!cut.length) {
        phase = "join";
        return;
      }
      record({ kind: "cut", axis: cut[0], at: cut[1] }, [...tones, made++]);
      return;
    }
    const pair = lab.join();
    if (!pair.length) {
      phase = "done";
      const before = story.find((s) => s.kind === "cut" && s.ids.length === most.value);
      if (lab.settle()) record({ kind: "back" }, before.tones);
      return;
    }
    const last = tones.pop();
    if (pair[1] < tones.length) tones[pair[1]] = last;
    record({ kind: "join" }, tones);
  }

  function show() {
    const index = Math.min(steps.step, story.length - 1);
    const now = story[index];
    const count = now.ids.length;
    numbers.set({ pieces: count, extra: share(now.extra), air: share(now.worst) });
    mark(now.kind);
    if (now.kind === "start") say(now.worst > 0 ? "One hull around everything. It fills every dent and every hole." : "One hull is enough. This solid has no dents.");
    else if (now.kind === "cut") {
      const before = story[index - 1].extra;
      say(`A cut across ${"xyz"[now.axis]}. ${before - now.extra > 0.005 ? `The extra volume goes from ${share(before)} to ${share(now.extra)}.` : "It saves almost nothing, but it makes room for better cuts."}`);
    } else if (now.kind === "back") say(`Joining went wrong this time. The first ${count} pieces from cutting alone fit better, so they are back.`);
    else say("Two pieces become one. Of all pairs, their common hull is the one that adds the least volume.");
    const line = (name, color, kinds) => ({ name, color, points: story.filter((s, i) => kinds(s, i)).map((s) => [s.ids.length, 100 * s.extra]).sort((a, b) => a[0] - b[0]) });
    const cutting = (s) => s.kind === "start" || s.kind === "cut";
    const turn = story.findLastIndex(cutting);
    const series = [line("Cutting", "s1", cutting)];
    if (turn < story.length - 1) series.push(line("Joining", "s2", (s, i) => i >= turn && s.kind !== "back"));
    chart.update({ series, marker: count });
    view.dirty = true;
  }

  /** Where something goes when the pieces are pulled apart. */
  const moved = (p) => scale(sub(p, view.target), apart.value);

  function draw() {
    const now = story[Math.min(steps.step, story.length - 1)];
    view.clear();
    if (showAir.checked) {
      solids.draw([{ mesh: whole.mesh, color: mix(colors.muted, colors.stage, 0.35) }, { mesh: now.air, color: colors.s2 }]);
    } else {
      solids.draw(now.ids.map((id, i) => {
        const { mesh, middle } = looks.get(id);
        return { mesh, place: moved(middle), color: tone(now.tones[i]) };
      }));
      if (now.kind === "cut") plane(now);
    }
    view.flush();
  }

  /** The plane of the cut, as large as the two new pieces. */
  function plane({ axis, at, ids }) {
    const fresh = Math.max(...ids);
    const both = [fresh, fresh - 1].flatMap((id) => looks.get(id).points);
    const [u, v] = [(axis + 1) % 3, (axis + 2) % 3];
    const range = (k) => [Math.min(...both.map((p) => p[k])) - 0.08, Math.max(...both.map((p) => p[k])) + 0.08];
    const [[u0, u1], [v0, v1]] = [range(u), range(v)];
    const middle = both.reduce((sum, p) => sum.map((x, k) => x + p[k] / both.length), [0, 0, 0]);
    middle[axis] = at;
    const shift = moved(middle);
    const corner = (a, b) => {
      const p = [0, 0, 0];
      [p[axis], p[u], p[v]] = [at + shift[axis], a + shift[u], b + shift[v]];
      return p;
    };
    view.polygon([corner(u0, v0), corner(u1, v0), corner(u1, v1), corner(u0, v1)], { fill: fade(colors.ink, 0.1), stroke: colors.ink, width: 1.5 });
  }

  restart(true);
  return {
    redraw() {
      view.dirty = true;
    },
    frame(dt) {
      if (phase !== "done") {
        const begin = performance.now();
        while (phase !== "done" && performance.now() - begin < BUDGET) advance();
        grow();
      }
      steps.tick(dt);
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
