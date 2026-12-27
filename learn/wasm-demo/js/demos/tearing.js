// A curtain that tears. The pointer pulls it or cuts it, and a ball can fly through it.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { ClothSkin, sphere } from "../cloth-skin.js";

const [COLUMNS, ROWS, SPACING, TOP] = [41, 33, 0.025, 0.98];
const FRAME = 1 / 60;
/** The cloth looks for tears this many times per picture, so a tear can run faster. */
const PARTS = 4;
/** With only 3 small steps, threads get too long for a moment when paper lands, and it tears. */
const SUBSTEPS = 8;
/**
 * After this many milliseconds, the rest of the picture waits. A curtain that fell into a thousand
 * crumbs is a lot of work. Then time runs slower, but the page does not stop.
 */
const BUDGET = 12;
/** The hand holds a patch of this radius, not a single particle. */
const HAND = 0.05;
/** Slower than about 7 m/s, the ball takes light paper along, and it rips off at the bar. */
const BALL = { radius: 0.075, height: 0.52, speed: 9, from: 1.1 };
/** The slider for the yield point ends with a thread that never yields. */
const NEVER = 41;
/** Compliance in m/N, yield point and breaking point in percent, and hardening. */
const MATERIALS = {
  paper: { name: "Paper", compliance: 1e-4, yields: NEVER, breaks: 12, hardening: 0 },
  fabric: { name: "Stretchy fabric", compliance: 1e-3, yields: NEVER, breaks: 45, hardening: 0 },
  foil: { name: "Plastic foil", compliance: 3e-4, yields: 6, breaks: 130, hardening: 0.1 },
};
const TEXTS = {
  paper: "Paper hardly stretches and breaks soon. Pull it at the lower edge or in the middle.",
  fabric: "This fabric gets a lot longer before a thread breaks. Then the stretched threads snap back.",
  foil: "The foil gives way and stays long, so the pull reaches many threads before the first one breaks. The second color shows where it stays stretched.",
};

export function mount(root, { TearLab }) {
  const material = choice(root, "Material", Object.entries(MATERIALS).map(([id, m]) => [id, m.name]), "paper", (id) => {
    yields.value = MATERIALS[id].yields;
    breaks.value = MATERIALS[id].breaks;
    restart();
  });
  const canvas = stage(root, "A curtain in 3D. Pull it or cut it with the pointer, or drag beside it to turn the view.", "tall");
  legend(root, [["s1", "Goes back"], ["s2", "Stays stretched"]]);
  const say = caption(root);
  const bar = controls(root);
  const tool = bar.select("The pointer", [["pull", "pulls the cloth"], ["cut", "cuts the cloth"]], "pull", () => settings());
  const yields = bar.slider("Yields at a stretch of", { min: 1, max: NEVER, value: NEVER, format: (v) => (v === NEVER ? "never" : `${v} %`) }, () => settings());
  const breaks = bar.slider("Breaks at a stretch of", { min: 2, max: 200, value: 12, format: (v) => `${v} %` }, () => settings());
  bar.button("Throw a ball", () => (ball = { z: BALL.from }));
  bar.button("Cut it in two", () => {
    lab.cut(new Float32Array([-0.7, 0.62, 0, 0.7, 0.45, 0]), 0, 0, 1);
    update();
  });
  bar.button("New curtain", () => restart());
  const numbers = readouts(root, { torn: "Torn edges", pieces: "Pieces", mass: "Mass that hangs or flies", crossed: "Pairs that cut through each other", time: "Computing time for a picture" });
  const view = new View(canvas, { target: [0, 0.52, 0], fit: [0.76, 0.56], yaw: 0.5, pitch: 0.16 });
  const solids = new Solids(view);
  const mesh = sphere(BALL.radius - 0.008);
  const watch = new Stopwatch();
  let lab = null;
  let skin = null;
  let positions = null;
  let torn = 0;
  let held = null;
  let ball = null;
  let path = null;
  let frames = 0;

  function settings() {
    const { compliance, hardening } = MATERIALS[material.value];
    lab.setMaterial(compliance, yields.value === NEVER ? Infinity : yields.value / 100, hardening, breaks.value / 100, 180);
    say(tool.value === "cut" ? "Draw a line across the curtain. Time stands still until you let go." : TEXTS[material.value]);
  }

  function restart() {
    lab?.free();
    if (skin) solids.free(skin);
    lab = new TearLab(COLUMNS, ROWS, SPACING, TOP - 0.5 * SPACING * (ROWS - 1), true);
    for (let i = 0; i < COLUMNS; i++) lab.pin(i);
    lab.setFloor(0.004);
    lab.setCloth(0.05, 0.4, SUBSTEPS);
    positions = lab.positions();
    skin = new ClothSkin(lab.triangles(), positions);
    [torn, held, ball, path, frames] = [0, null, null, null, 0];
    watch.value = 0;
    settings();
  }

  /** Takes over what the simulation changed. */
  function update() {
    positions = lab.positions();
    const stretched = yields.value === NEVER ? undefined : lab.permanentStretch().map((s) => Math.min(2.5 * s, 1));
    if (lab.tornEdges() === torn) {
      skin.move(positions, stretched);
    } else {
      torn = lab.tornEdges();
      skin.tear(lab.triangles(), positions, stretched);
    }
    view.dirty = true;
  }

  draggable(view, () => (tool.value === "cut" ? [] : Array.from({ length: positions.length / 3 }, (_, i) => ({
    at: [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]],
    reach: 25,
    move: (place) => {
      held = i;
      lab.grab(i, HAND, place[0], Math.max(place[1], 0.02), place[2]);
    },
  }))));
  // The view turns with the pointer too, so a cut has to come first.
  canvas.addEventListener("pointerdown", (e) => {
    if (tool.value !== "cut") return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    path = [view.unproject(e)];
  }, { capture: true });
  canvas.addEventListener("pointermove", (e) => {
    if (!path) return;
    const place = view.unproject(e);
    const last = path.at(-1);
    if (Math.hypot(...place.map((x, k) => x - last[k])) < SPACING) return;
    path.push(place);
    // The older part of the path is cut already. One more line shows how the path turns.
    lab.cut(new Float32Array(path.slice(-3).flat()), ...view.ray(e).direction);
    update();
  });
  const letGo = () => {
    if (path) view.busy = false;
    if (held != null) lab.release();
    held = path = null;
    view.dirty = true;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function step() {
    const start = performance.now();
    for (let i = 0; i < PARTS && performance.now() - start < BUDGET; i++) {
      if (ball) {
        ball.z -= (BALL.speed * FRAME) / PARTS;
        lab.setBall(0.05, BALL.height, ball.z, BALL.radius);
      }
      lab.step(FRAME / PARTS);
    }
    if (ball && ball.z < -BALL.from) {
      ball = null;
      lab.setBall(0, 0, 0, 0);
    }
  }

  function draw() {
    view.clear();
    view.floor(1, 0.25);
    const items = [{ mesh: skin, color: colors.s1, core: yields.value === NEVER ? mix(colors.s1, colors.stage, 0.45) : colors.s2 }];
    if (ball) items.push({ mesh, place: [0.05, BALL.height, ball.z], color: colors.shape });
    solids.draw(items, { shadows: true });
    const half = 0.5 * SPACING * COLUMNS;
    view.capsule([-half, TOP, 0], [half, TOP, 0], 0.012, colors.shape);
    if (path) path.slice(1).forEach((p, i) => view.line(path[i], p, colors.ink, 2, { lift: 50 }));
    view.flush();
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      // Time stands still during a cut. A piece that falls would move under the scissors.
      if (!path) watch.run(step);
      update();
      // To count pieces and pairs takes a while, and nobody reads numbers that change so fast.
      if (frames++ % 10 === 0) {
        numbers.set({ torn, pieces: lab.pieces(), mass: `${digits(1000 * lab.mass(), 4)} g`, crossed: lab.crossedPairs(), time: `${digits(watch.value, 2)} ms` });
      }
      draw();
      view.dirty = false;
    },
  };
}
