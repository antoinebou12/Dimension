// Magnets in a tray or without gravity. Drag them, flip them, and watch them snap together.

import { View, colors, fade, mix } from "../view.js";
import { Solids, solid } from "../solids.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";
import { clamp, mulAdd } from "../math.js";

/** Half of the width and depth of the room, and its height, in centimeters. */
const ROOM = [20, 13, 18];
const NEEDLES = [20, 13];
const RADIUS = 0.5;
const SCENES = {
  bars: { count: 6, balls: 4, place: "tray", seed: 5, note: "Bars in a tray. Opposite poles find each other, and the bars form chains or lie side by side. Take one by its end and pull it away." },
  space: { count: 6, balls: 4, place: "space", seed: 3, note: "The same bars without gravity. Only the walls and a bit of air slow them down. They turn first, and then they fall towards each other." },
  balls: { count: 14, balls: 1, place: "tray", seed: 8, note: "Round magnets roll, so even a weak pull moves them. They like to form chains, and a long chain may close to a ring." },
};
/** Seconds without motion after which the scene sleeps. */
const CALM = 1.5;

/** A rod with round ends along x. Its south half has x < 0. */
function rod(half) {
  const profile = [];
  for (let i = 0; i <= 6; i++) profile.push([-half - RADIUS * Math.cos((i * Math.PI) / 12), RADIUS * Math.sin((i * Math.PI) / 12)]);
  if (half) profile.push([0, RADIUS], [half, RADIUS]);
  for (let i = 5; i >= 0; i--) profile.push([half + RADIUS * Math.cos((i * Math.PI) / 12), RADIUS * Math.sin((i * Math.PI) / 12)]);
  const around = 20;
  const points = profile.flatMap(([x, r]) =>
    Array.from({ length: around }, (_, k) => [x, r * Math.cos((2 * Math.PI * k) / around), r * Math.sin((2 * Math.PI * k) / around)]));
  const triangles = [];
  for (let i = 0; i + 1 < profile.length; i++) {
    for (let k = 0; k < around; k++) {
      const [a, b] = [i * around + k, i * around + ((k + 1) % around)];
      if (i > 0) triangles.push(a, b, b + around);
      if (i + 2 < profile.length || i === 0) triangles.push(a, b + around, a + around);
    }
  }
  return solid(points, triangles, (t) => t[0][0] + t[1][0] + t[2][0] < 0);
}

/** The shortest turn from the x axis to a direction, as a quaternion. */
function turnTo([x, y, z]) {
  if (x < -0.99999) return [0, 0, 1, 0];
  const size = Math.sqrt(2 * (1 + x));
  return [size / 2, 0, -z / size, y / size];
}

export function mount(root, { MagnetScene }) {
  const kind = choice(root, "Scene", [["bars", "Bars in a tray"], ["space", "Bars without gravity"], ["balls", "Balls in a tray"]], "bars", () => start());
  const canvas = stage(root, "Magnets with a red north pole and a blue south pole, between small compass needles, in 3D", "tall");
  legend(root, [["low", "North pole, and where the needles point"], ["high", "South pole"]]);
  const say = caption(root);
  const bar = controls(root);
  const strength = bar.slider("Strength of the magnets", { min: 0, max: 1.4, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)} T` }, (v) => {
    scene.setStrength(v);
    wake();
  });
  const friction = bar.slider("Friction", { min: 0, max: 0.6, step: 0.05, value: 0.3, format: (v) => v.toFixed(2) }, (v) => {
    scene.setFriction(v);
    wake();
  });
  const needles = bar.toggle("Compass needles", true, () => wake());
  bar.button("Flip a magnet", () => {
    scene.flip(next);
    next = (next + 1) % SCENES[kind.value].count;
    wake();
  });
  bar.button("Shake", () => {
    scene.shake();
    wake();
  });
  bar.button("Start again", () => start());
  const numbers = readouts(root, { pull: "Strongest pull on one magnet", weight: "That is", touching: "Magnets that touch", steps: "Steps per second", time: "Time for the physics" });

  const view = new View(canvas, { fit: [24, 16.5], target: [0, 0.5, 0], yaw: 0.25, pitch: 0.85 });
  const solids = new Solids(view);
  const looks = { bars: rod(1.5), balls: rod(0) };
  looks.space = looks.bars;
  const watch = new Stopwatch();
  let scene = null;
  let places = [];
  let held = null;
  let next = 0;
  /** Seconds since something moved. */
  let calm = 0;
  let dirty = true;

  function wake() {
    calm = 0;
    dirty = true;
  }

  function start() {
    scene?.free();
    const { count, balls, place, seed, note } = SCENES[kind.value];
    scene = new MagnetScene(count, balls, strength.value, place, seed);
    scene.setFriction(friction.value);
    [held, next] = [null, 0];
    const space = kind.value === "space";
    Object.assign(view, { target: [0, space ? 8 : 0.5, 0], fit: space ? [24, 17] : [24, 16.5], pitch: space ? 0.4 : 0.85 });
    view.resize();
    places = groups(scene.magnets(), 6);
    say(note);
    wake();
  }

  /** The place under the pointer: on the height of the hand in the tray, or at its depth. */
  function under(e, at) {
    if (kind.value === "space") return view.unproject(e, at);
    const { origin, direction } = view.ray(e);
    const t = (at[1] - origin[1]) / direction[1];
    // A flat view has no place on the floor for pointers above the horizon.
    return t > 0 && t < 4 ? mulAdd(origin, direction, t) : view.unproject(e, at);
  }

  function pull(e) {
    const at = under(e, held.target);
    held.target = at.map((v, k) => clamp(v, k === 1 ? 0 : -[ROOM[0], 0, ROOM[1]][k], [ROOM[0], ROOM[2], ROOM[1]][k]));
    scene.hold(held.magnet, held.along, held.target);
    wake();
  }

  canvas.addEventListener("pointerdown", (e) => {
    const { origin, direction } = view.ray(e);
    const found = scene.pick(origin, direction);
    if (!found.length) return;
    const [magnet, along] = found;
    const [x, y, z, ...axis] = places[magnet];
    held = { magnet, along, target: mulAdd([x, y, z], axis, along) };
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    pull(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (held) {
      pull(e);
      return;
    }
    const { origin, direction } = view.ray(e);
    canvas.style.cursor = scene.pick(origin, direction).length ? "grab" : "";
  });
  // A finger on a magnet moves the magnet, and a finger beside it still scrolls the page.
  canvas.addEventListener("touchstart", (e) => held && e.preventDefault(), { passive: false });
  for (const end of ["pointerup", "pointercancel"]) {
    canvas.addEventListener(end, () => {
      [held, view.busy] = [null, false];
      scene.letGo();
      wake();
    });
  }

  function drawNeedles() {
    const [columns, rows] = NEEDLES;
    const field = scene.compass(columns, rows);
    const gray = mix(colors.shape, colors.stage, 0.25);
    for (let i = 0; i < columns * rows; i++) {
      const [bx, , bz, size] = field.subarray(4 * i, 4 * i + 4);
      if (!size) continue;
      const x = ((2 * (i % columns) + 1) / columns - 1) * ROOM[0];
      const z = ((2 * Math.floor(i / columns) + 1) / rows - 1) * ROOM[1];
      // A needle that points up or down looks short from above.
      const [dx, dz] = [0.82 * bx, 0.82 * bz];
      const [nx, nz] = [-0.22 * dz, 0.22 * dx];
      // From the field of the Earth, 0.05 mT, up to 5 mT.
      const strong = clamp(0.3 + 0.35 * Math.log10(size / 0.05), 0.15, 1);
      const side = [[x + nx, 0, z + nz], [x - nx, 0, z - nz]];
      view.polygon([[x + dx, 0, z + dz], ...side], { fill: fade(colors.low, strong), lift: -2e3 });
      view.polygon([[x - dx, 0, z - dz], ...side], { fill: fade(gray, strong), lift: -2e3 });
    }
  }

  function draw() {
    view.clear();
    const [w, d, h] = ROOM;
    view.polygon([[-w, 0, -d], [-w, 0, d], [w, 0, d], [w, 0, -d]], { fill: fade(colors.shape, 0.12), stroke: colors.muted, width: 1.5, lift: -3e3 });
    if (kind.value === "space") view.wireBox([-w, 0, -d], [w, h, d], colors.line, 1, { lift: -2e3 });
    if (needles.checked) drawNeedles();
    const items = places.map(([x, y, z, ...axis]) => ({ mesh: looks[kind.value], place: [x, y, z], turn: turnTo(axis), color: colors.low, core: colors.high }));
    solids.draw(items, { shadows: true });
    if (held) {
      const [x, y, z, ...axis] = places[held.magnet];
      view.line(mulAdd([x, y, z], axis, held.along), held.target, colors.ink, 1.5, { dash: [4, 4], lift: 100 });
      view.dot(held.target, 5, colors.ink, { lift: 100 });
    }
    view.flush();
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (calm < CALM || held) {
        watch.run(() => scene.advance(dt));
        const now = groups(scene.magnets(), 6);
        const moved = now.some((m, i) => m.some((v, k) => Math.abs(v - places[i][k]) > 2e-4));
        calm = moved ? 0 : calm + dt;
        places = now;
        dirty ||= moved;
        const [newtons, times] = scene.strongestPull();
        numbers.set({
          pull: `${digits(newtons, 2)} N`,
          weight: `${times < 9.95 ? digits(times, 2) : Math.round(times)} times its weight`,
          touching: `${scene.touching()} of ${places.length}`,
          steps: Math.round(scene.stepsPerSecond()),
          time: `${watch.value.toFixed(1)} ms`,
        });
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
