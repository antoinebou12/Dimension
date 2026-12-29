// A ball falls on a trampoline. The switch decides whether the cloth can push it back, and the dashed
// circle is the ball of the other case.

import { View, colors, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { film } from "../film.js";
import { groups } from "../fields.js";
import { Solids, solid } from "../solids.js";
import { ClothSkin, sphere } from "../cloth-skin.js";

const PICTURES = 60;
const SECONDS = 2;
/** A bounce is over in a moment, so the film is slower than real time. */
const PACE = 0.5;
/** The ball is deep in the cloth here, for people who want no motion. */
const STILL = 0.36;
/** Height of the legs. The shadows fall on height 0. */
const LEGS = 0.55;
/** Half of the side of the cloth. */
const HALF = 0.5;
/** Length of the arrow for a force that is as large as the weight of the ball. */
const WEIGHT = 0.05;

/** Four bars around the cloth, and four legs. */
function frame() {
  const t = 0.018;
  const boxes = [];
  for (const s of [-1, 1]) {
    boxes.push([[-HALF - t, -t, s * HALF - t], [HALF + t, t, s * HALF + t]]);
    boxes.push([[s * HALF - t, -t, -HALF - t], [s * HALF + t, t, HALF + t]]);
    for (const r of [-1, 1]) boxes.push([[s * HALF - t, -LEGS, r * HALF - t], [s * HALF + t, -t, r * HALF + t]]);
  }
  const quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
  return solid(
    boxes.flatMap((ends) => Array.from({ length: 8 }, (_, i) => [ends[i >> 2][0], ends[(i >> 1) & 1][1], ends[i & 1][2]])),
    boxes.flatMap((_, k) => quads.flatMap(([a, b, c, d]) => [a, d, c, a, c, b].map((i) => 8 * k + i))),
  );
}

/** Every second thread as lines. */
function threads(positions) {
  const side = Math.sqrt(positions.length / 3);
  const lines = [];
  for (let r = 0; r < side; r += 2) {
    for (let c = 1; c < side; c++) {
      for (const i of [r * side + c - 1, r * side + c, (c - 1) * side + r, c * side + r]) {
        lines.push(positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]);
      }
    }
  }
  return new Float32Array(lines);
}

export function mount(root, { TrampolineFilm }) {
  const pushes = controls(root).toggle("The cloth pushes back", true, () => time.goOn());
  const canvas = stage(root, "A ball falls on a square trampoline in 3D. Drag to turn the view.", "tall");
  const pair = h("div", { class: "pair" });
  pair.style.marginTop = "0.75rem";
  root.append(pair);
  const [left, right] = [
    stage(pair, "Height of the ball over time, with and without the push of the cloth", "low"),
    stage(pair, "Force of the cloth on the ball over time, with and without the push", "low"),
  ];
  legend(root, [["s1", "Pushes back"], ["muted", "Does not"]]);
  const say = caption(root);
  const bar = controls(root);
  const time = film(bar, { seconds: SECONDS, still: STILL });
  const mass = bar.slider("Ball", { min: 0.1, max: 1, step: 0.05, value: 0.25, format: (v) => `${v.toFixed(2)} kg` }, () => restart());
  const stiffness = bar.slider("Threads", { min: 300, max: 1500, step: 100, value: 500, format: (v) => `${v} N/m` }, () => restart());
  const numbers = readouts(root, { sag: "Deepest sag", rebound: "Rebound", impulse: "Impulse of the first bounce" });

  const view = new View(canvas, { target: [0, 0.4, 0], fit: [0.85, 0.6], yaw: 0.55, pitch: 0.32 });
  const [heights, forces] = [new View(left, { flat: true }), new View(right, { flat: true })];
  const solids = new Solids(view);
  const bars = frame();
  let lab = null;
  let skin = null;
  let ball = null;
  let dirty = true;

  function restart() {
    lab?.free();
    lab = new TrampolineFilm(mass.value, stiffness.value);
    ball ??= sphere(lab.radius);
    skin ??= new ClothSkin(lab.triangles(), lab.places(true, 0));
    time.again();
  }

  /** Everything about a run until now. It may have ended before. */
  function run(pushesBack) {
    const picture = Math.round(time.time * PICTURES);
    const all = groups(lab.numbers(pushesBack, picture), 5).slice(0, picture + 1);
    const past = all.map(([height, sag, force, x, z], i) => ({ time: i / PICTURES, height, sag, force, x, z }));
    return { ...past.at(-1), past, ended: past.length <= picture };
  }

  function write({ past, ended }) {
    const sag = Math.max(...past.map((p) => p.sag));
    const touch = past.findIndex((p) => p.force > 0);
    const away = touch < 0 ? -1 : past.findIndex((p, i) => i > touch && p.force === 0);
    const first = touch < 0 ? [] : past.slice(touch, away < 0 ? undefined : away);
    const cm = (x) => `${(100 * x).toFixed(1)} cm`;
    numbers.set({
      sag: cm(Math.max(0, sag)),
      rebound: away < 0 ? "–" : cm(Math.max(...past.slice(away).map((p) => p.height))),
      impulse: `${(first.reduce((sum, p) => sum + p.force, 0) / PICTURES).toFixed(2)} N·s`,
    });
    say(!pushes.checked
      ? ended
        ? "The ball does not feel the cloth, so it never stops. Here the first thread would tear."
        : "The path of the ball is fixed. The cloth has to follow it."
      : away < 0
        ? "The deeper the ball sinks, the harder the cloth pushes."
        : "The cloth gave back a part of the energy. The rest is now a tremble in the cloth.");
  }

  function drawScene(now, other) {
    view.clear();
    view.floor(1, 0.25);
    skin.move(lab.places(pushes.checked, Math.round(time.time * PICTURES)));
    skin.lines = threads(skin.positions);
    const place = [0, LEGS, 0];
    const middle = (p) => [p.x, LEGS + p.height + lab.rest + lab.radius + 0.02, p.z];
    solids.draw([
      { mesh: bars, place, color: colors.shape },
      { mesh: skin, place, color: colors.s1, core: mix(colors.s1, colors.stage, 0.45) },
      { mesh: ball, place: middle(now), color: colors.s2 },
    ], { shadows: true });
    if (!other.ended) {
      const [x, y] = view.project(middle(other));
      view.push(0, (c) => {
        c.beginPath();
        c.arc(x, y, lab.radius * view.scale, 0, 2 * Math.PI);
        c.setLineDash([5, 5]);
        c.strokeStyle = colors.muted;
        c.lineWidth = 1.5;
        c.stroke();
        c.setLineDash([]);
      });
    }
    if (now.force > 0) view.arrow(middle(now), [0, (WEIGHT * now.force) / (9.81 * mass.value), 0], colors.ink, 3, 50);
    view.flush();
  }

  function drawChart(chart, runs, name, key, [low, high]) {
    chart.clear();
    const axes = new Plot(chart, { x: [0, SECONDS], y: [low, high], box: [48, 26, -16, -38] });
    axes.axes({ x: "Seconds", y: name });
    axes.line([[time.time, low], [time.time, high]], colors.muted, 1.5, [6, 5]);
    runs.forEach((r, i) => {
      const color = i ? colors.s1 : colors.muted;
      axes.line(r.past.map((p) => [p.time, p[key]]), color, 2.5);
      axes.dot([r.past.at(-1).time, r[key]], 5, color);
    });
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (time.tick(PACE * dt) || dirty || view.dirty || heights.dirty || forces.dirty) {
        const runs = [run(false), run(true)];
        const now = runs[Number(pushes.checked)];
        write(now);
        drawScene(now, runs[Number(!pushes.checked)]);
        drawChart(heights, runs.map((r) => ({ ...r, height: 100 * r.height, past: r.past.map((p) => ({ ...p, height: 100 * p.height })) })), "Height of the ball in cm", "height", [-40, 30]);
        const strongest = Math.max(10, ...runs[1].past.map((p) => p.force));
        drawChart(forces, runs, "Force on the ball in N", "force", [0, 1.12 * strongest]);
      }
      dirty = view.dirty = heights.dirty = forces.dirty = false;
    },
  };
}
