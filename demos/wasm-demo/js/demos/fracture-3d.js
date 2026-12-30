// A steel ball that breaks a vase, a window pane or a block. A click throws it at the place under the
// pointer, and a drag turns the view.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";
import { Shards } from "../shards.js";
import { add, axisAngle, clamp, mulAdd, normalize, rotate, sub } from "../math.js";

const ROOM = 0.5;
/** Milliseconds of computing for each picture. */
const BUDGET = 11;
/** Seconds of the world for each second on the screen: while the ball flies, in its hit, and at most afterwards. */
const PACE = { flight: 1 / 15, hit: 1 / 1200, later: 1 / 60, free: 1 };
const SHAPES = {
  vase: { name: "Vase", count: 200, aim: [0, 0.125, 0.07], home: { target: [0, 0.1, 0], fit: [0.2, 0.145] }, near: 0.075 },
  pane: { name: "Window pane", count: 200, aim: [0.03, 0.25, 0.0025], home: { target: [0, 0.2, 0], fit: [0.25, 0.22] }, near: 0.1 },
  block: { name: "Block", count: 150, aim: [0.01, 0.075, 0.06], home: { target: [0, 0.06, 0], fit: [0.19, 0.125] }, near: 0.075 },
};
const KINDS = {
  glass: { name: "Glass", skin: () => mix("#8fd0c8", colors.s1, 0.2), core: () => mix("#4fae9f", colors.s1, 0.25) },
  ceramic: { name: "Ceramics", skin: () => "#e9e3d6", core: () => "#c9825b" },
  metal: { name: "Aluminium", skin: () => "#b4bcc6", core: () => "#8d96a1" },
};
/** The frame that holds the pane. */
const POSTS = [
  ...[-1, 1].map((side) => ({ middle: [side * 0.157, 0.195, 0], half: [0.008, 0.195, 0.011] })),
  ...[-1, 1].map((side) => ({ middle: [side * 0.157, 0.006, 0], half: [0.016, 0.006, 0.07] })),
];

export function mount(root, { CrashLab }) {
  const shape = choice(root, "What the ball hits", Object.entries(SHAPES).map(([id, { name }]) => [id, name]), "vase", () => restart());
  const canvas = stage(root, "A body that breaks into pieces. Click on it to throw a steel ball", "tall");
  const view = new View(canvas, { ...SHAPES.vase.home, yaw: 0.5, pitch: 0.24 });
  const shards = new Shards(view, { low: [-ROOM, 0, -ROOM], high: [ROOM, 0.42, ROOM] });
  const bar = controls(root);
  const kind = bar.select("Material", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "glass", () => restart());
  const speed = bar.slider("Speed", { min: 1, max: 20, value: 14, format: (v) => `${v} m/s` });
  const size = bar.slider("Steel ball", { min: 16, max: 40, step: 2, value: 26, format: (v) => `${v} mm, ${Math.round(1e3 * weight(v))} g` });
  iconButton(bar, "throw", "Throw the ball", () => shoot(null));
  iconButton(bar, "again", "A new one", () => {
    seed += 1;
    restart();
  });
  const numbers = readouts(root, { ball: "Ball before and after", motion: "Pieces fly", cracks: "Cracks and flow", lost: "Sound and heat", parts: "Parts", pace: "Slow motion" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Where the energy of the ball goes in the first hit", x: "Milliseconds since the hit", y: "Energy", height: 210, format: (v) => `${digits(v, 3)} J` });
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let seed = 1;
  let lab, state, aimed, pieces, poses, loads;

  /** A new body. The pieces around `near` are smaller. */
  function build(near) {
    lab?.free();
    lab = new CrashLab(shape.value, kind.value, SHAPES[shape.value].count, seed, new Float64Array(near));
    [poses, loads] = [lab.poses(), lab.loads()];
    pieces = { triangles: lab.triangles(), owners: lab.owners(), poses, loads };
    dress();
  }

  /** Gives the pieces, the frame and a ball of the current size to the picture. */
  function dress() {
    shards.load(pieces, size.value / 2000, shape.value === "pane" ? POSTS : []);
  }

  function restart() {
    const { home, aim } = SHAPES[shape.value];
    build(aim);
    aimed = null;
    state = { phase: "ready", pace: 1, real: 1, clock: 0, debt: 0, heat: 0, whole: true, curve: [], parts: 1 };
    Object.assign(view, { target: [...home.target], fit: [...home.fit] });
    chart.update({ series: [{ name: "Ball", color: "s1", points: [[0, 0], [1, 0]] }] });
    view.resize();
  }

  /** The ball comes from the side of the person who looks, but a little from the left. */
  function shoot(place) {
    const { home, aim } = SHAPES[shape.value];
    const target = place ?? (state.whole ? aim : highest());
    if (state.whole) build(target);
    const eye = add(home.target, view.fromView([0, 0, 1]));
    const way = rotate(axisAngle([0, 1, 0], -0.45), normalize(sub(eye, home.target)));
    const radius = size.value / 2000;
    const from = mulAdd(target, way, 0.34).map((x, k) => (k === 1 ? Math.max(x, radius + 0.01) : clamp(x, -0.45, 0.45)));
    const velocity = normalize(sub(target, from)).map((x) => x * speed.value);
    lab.shoot(new Float64Array(from), new Float64Array(velocity), radius);
    dress();
    Object.assign(state, { phase: "flight", debt: 0, curve: [], target, whole: false });
  }

  /** The middle of the piece that is farthest up, for a second throw without a click. */
  function highest() {
    let best = [0, 0, 0];
    for (let i = 0; i < poses.length; i += 8) if (poses[i + 1] > best[1]) best = [...poses.subarray(i, i + 3)];
    return best;
  }

  function target(event) {
    const { origin, direction } = view.ray(event);
    const hit = lab.aim(new Float64Array(origin), new Float64Array(direction));
    return hit.length ? [...hit] : null;
  }

  let down = null;
  canvas.addEventListener("pointerdown", (e) => (down = [e.clientX, e.clientY]));
  canvas.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "touch") aimed = target(e);
    canvas.style.cursor = aimed ? "crosshair" : "";
  });
  canvas.addEventListener("pointerleave", () => (aimed = null));
  canvas.addEventListener("pointerup", (e) => {
    if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) < 6) {
      const place = target(e);
      if (place) shoot(place);
    }
    down = null;
  });

  const HIT = 2;

  function advance(dt) {
    if (lab.phase === HIT && state.phase === "flight") Object.assign(state, { phase: "hit", start: state.clock });
    if (lab.phase !== HIT && state.phase === "hit") Object.assign(state, { phase: "after", pace: PACE.later });
    if (state.phase === "flight") state.pace = PACE.flight;
    else if (state.phase === "hit") state.pace = PACE.hit;
    else state.pace = Math.min(PACE.free, state.pace * Math.exp(2.2 * dt));
    state.debt += state.pace * dt;
    const phase = state.phase;
    const [begin, clock] = [performance.now(), state.clock];
    while (state.debt > 0 && performance.now() - begin < BUDGET && lab.phase !== 0) {
      if (phase === "flight" && lab.phase === HIT) break;
      if (phase === "hit" && lab.phase !== HIT) break;
      const time = lab.advance(state.debt, 40);
      state.debt -= time;
      state.clock += time;
      if (phase === "hit") record();
    }
    // The world waits for a slow computer, so the real pace can be lower than the wanted one.
    const real = clamp((state.clock - clock) / Math.max(dt, 1e-3), 1e-6, 1);
    state.real = phase === state.before ? state.real * (real / state.real) ** 0.1 : real;
    state.before = phase;
    state.debt = Math.min(state.debt, state.pace * dt);
    const goal = phase === "hit" ? 1 : 0;
    state.heat += (goal - state.heat) * (1 - Math.exp(-6 * dt));
    [poses, loads] = [lab.poses(), lab.loads()];
  }

  function record() {
    const { curve } = state;
    const time = 1000 * (state.clock - state.start);
    if (curve.length && time - curve.at(-1).time < 0.015) return;
    const [, ball, motion, elastic, cracks] = lab.energies();
    curve.push({ time, ball, motion, elastic, cracks });
  }

  /** In the hit, the view comes closer, and goes back when the pieces fly. */
  function look(dt) {
    const { home, near } = SHAPES[shape.value];
    const close = !calm && (state.phase === "hit" || (state.phase === "after" && state.pace < 0.03));
    const goal = close ? { target: state.target, fit: [near, near] } : home;
    const share = 1 - Math.exp(-3.5 * dt);
    view.target = view.target.map((x, k) => x + share * (goal.target[k] - x));
    view.fit = view.fit.map((x, k) => x * (goal.fit[k] / x) ** share);
    view.scale = Math.min(view.width / (2 * view.fit[0]), view.height / (2 * view.fit[1]));
    view.far = 5 * Math.max(...view.fit);
  }

  function draw() {
    view.clear();
    const { skin, core } = KINDS[kind.value];
    shards.render({ poses, loads, ball: lab.ball(), material: kind.value, heat: state.heat, skin: skin(), core: core() });
    if (aimed && state.phase !== "flight" && state.phase !== "hit") crosshair(aimed);
    view.flush();
  }

  function crosshair(place) {
    const [x, y] = view.project(place);
    view.push(1e3, (c) => {
      for (const [color, width] of [[colors.stage, 5], [colors.s2, 2]]) {
        c.beginPath();
        c.arc(x, y, 9, 0, 7);
        for (const [a, b] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
          c.moveTo(x + 5 * a, y + 5 * b);
          c.lineTo(x + 14 * a, y + 14 * b);
        }
        c.strokeStyle = color;
        c.lineWidth = width;
        c.stroke();
      }
    });
  }

  function report() {
    const { phase, curve } = state;
    if (phase === "ready") {
      numbers.set({ ball: "–", motion: "–", cracks: "–", lost: "–", parts: "1", pace: "–" });
      say("Click or tap on it to throw the ball there. Drag to look around.");
      return;
    }
    const [before, ball, motion, , cracks, lost] = lab.energies();
    const { parts } = lab;
    const slow = 1 / state.real;
    numbers.set({
      ball: phase === "flight" ? joules(before) : `${joules(before)} → ${joules(ball)}`,
      motion: joules(motion),
      cracks: joules(cracks),
      lost: joules(lost),
      parts: String(parts),
      pace: slow < 1.5 ? "none" : `${digits(slow, 2)} times`,
    });
    const metal = kind.value === "metal";
    if (phase === "flight") say(`The ball flies with ${joules(before)} of energy.`);
    else if (phase === "hit") say("Stress runs through the body with the speed of sound. Orange pieces are near to breaking.");
    else if (parts > 1) say(`The first hit used ${percent(cracks / before)} of the energy of the ball for new cracks. ${metal ? "Metal also flows before it breaks." : "Most of the rest is in pieces that fly away, and in the ball."}`);
    else if (cracks > 1e-3) say(`It holds, but ${joules(cracks)} went into ${metal ? "metal that has flowed" : "cracks that did not get through"}.`);
    else say(metal ? "It holds. The metal bends like a spring, and then rings." : "It holds. No side had enough energy for a crack.");
    if (curve.length > 1 && phase === "hit") {
      const line = (name, color, key) => ({ name, color, points: curve.map((p) => [p.time, p[key]]) });
      chart.update({ series: [line("Ball", "s1", "ball"), line("Pieces fly", "s3", "motion"), line("In the bonds", "muted", "elastic"), line("Cracks and flow", "s2", "cracks")] });
    }
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      const busy = lab.phase !== 0 || state.heat > 0.01;
      if (busy) advance(dt);
      look(dt);
      draw();
      report();
    },
  };
}

const weight = (millimeters) => (4 / 3) * Math.PI * (millimeters / 2000) ** 3 * 7800;
const joules = (x) => (Math.abs(x) < 0.1 ? `${digits(1000 * Math.max(0, x), 2)} mJ` : `${digits(x, 3)} J`);
const percent = (x) => `${digits(100 * x, 2)} %`;
