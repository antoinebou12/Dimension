// Magnets on a table, seen from above. They slide, turn and snap together between iron filings.

import { View, colors, fade } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { drawMagnet } from "../magnet.js";
import { groups } from "../fields.js";
import { clamp } from "../math.js";

/** Half of the width and height of the table in centimeters. */
const TABLE = [20, 10];
const FILINGS = [64, 32];
const RADIUS = 0.5;
const SCENES = {
  two: { count: 2, balls: 4, seed: 6, note: "Take a bar by one end and bring it close to the other bar. Friction holds both of them until the pull is strong enough." },
  bars: { count: 7, balls: 4, seed: 4, note: "Bars that lie close enough have snapped together already. Friction holds the others in place. Drag one of them close." },
  balls: { count: 16, balls: 1, seed: 9, note: "Round magnets turn easily, so they always find a way to attract each other. Drag one along the others and collect a chain." },
};
/** Seconds without motion after which the scene sleeps. */
const CALM = 1;

export function mount(root, { MagnetScene }) {
  const kind = choice(root, "Magnets", [["two", "Two bars"], ["bars", "Seven bars"], ["balls", "Round magnets"]], "bars", () => start());
  const canvas = stage(root, "Magnets on a table from above, with iron filings that show the magnetic field", "tall");
  legend(root, [["low", "North pole"], ["high", "South pole"], ["s3", "Magnetic force on a magnet that is free"], ["muted", "Iron filings"]]);
  const say = caption(root);
  const bar = controls(root);
  const strength = bar.slider("Strength of the magnets", { min: 0, max: 1.4, step: 0.1, value: 1, format: (v) => `${v.toFixed(1)} T` }, (v) => {
    scene.setStrength(v);
    wake();
  });
  const friction = bar.slider("Friction with the table", { min: 0, max: 0.8, step: 0.05, value: 0.4, format: (v) => v.toFixed(2) }, (v) => {
    scene.setFriction(v);
    wake();
  });
  const filings = bar.toggle("Iron filings", true, () => wake());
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
  const numbers = readouts(root, { jump: "Two in a line jump from a gap of", pull: "Strongest pull on one magnet", touching: "Magnets that touch", time: "Time for the physics" });

  const view = new View(canvas, { flat: true, fit: [TABLE[0] + 0.4, TABLE[1] + 0.4] });
  const watch = new Stopwatch();
  let scene = null;
  let places = [];
  let pulls = [];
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
    const { count, balls, seed, note } = SCENES[kind.value];
    scene = new MagnetScene(count, balls, strength.value, "table", seed);
    scene.setFriction(friction.value);
    [held, next] = [null, 0];
    places = groups(scene.magnets(), 6);
    say(note);
    wake();
  }

  function pull(e) {
    held.target = view.unproject(e, [0, 0, 0]).map((v, k) => (k < 2 ? clamp(v, -TABLE[k], TABLE[k]) : 0));
    scene.hold(held.magnet, held.along, held.target);
    wake();
  }

  const under = (e) => {
    const { origin, direction } = view.ray(e);
    return scene.pick(origin, direction);
  };
  canvas.addEventListener("pointerdown", (e) => {
    const found = under(e);
    if (!found.length) return;
    held = { magnet: found[0], along: found[1] };
    canvas.setPointerCapture(e.pointerId);
    pull(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (held) pull(e);
    else canvas.style.cursor = under(e).length ? "grab" : "default";
  });
  // A finger on a magnet moves the magnet, and a finger beside it still scrolls the page.
  canvas.addEventListener("touchstart", (e) => held && e.preventDefault(), { passive: false });
  for (const end of ["pointerup", "pointercancel"]) {
    canvas.addEventListener(end, () => {
      if (!held) return;
      held = null;
      scene.letGo();
      wake();
    });
  }
  // Without a pointer, the arrow keys push one magnet after the other.
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
    if (!way) return;
    e.preventDefault();
    const [x, y] = held?.keys ? held.target : places[next];
    held = { magnet: next, along: 0, keys: true, target: [clamp(x + way[0], -TABLE[0], TABLE[0]), clamp(y + way[1], -TABLE[1], TABLE[1]), 0] };
    scene.hold(held.magnet, held.along, held.target);
    wake();
  });
  for (const end of ["keyup", "blur"]) {
    canvas.addEventListener(end, () => {
      if (!held?.keys) return;
      held = null;
      scene.letGo();
      wake();
    });
  }

  function drawFilings() {
    const [columns, rows] = FILINGS;
    const field = scene.compass(columns, rows);
    const c = view.context;
    const reach = 0.8 * Math.min(view.scale * (TABLE[0] / columns), view.scale * (TABLE[1] / rows));
    // One path for each shade of gray is much faster than one for each filing.
    const shades = Array.from({ length: 6 }, () => new Path2D());
    for (let i = 0; i < columns * rows; i++) {
      const size = field[4 * i + 3];
      if (!size) continue;
      // From the field of the Earth, 0.05 mT, up to 50 mT.
      const strong = clamp(Math.log10(size / 0.05) / 3, 0, 0.999);
      const x = view.width / 2 + ((2 * (i % columns) + 1) / columns - 1) * TABLE[0] * view.scale;
      const y = view.height / 2 - ((2 * Math.floor(i / columns) + 1) / rows - 1) * TABLE[1] * view.scale;
      const [dx, dy] = [reach * field[4 * i], -reach * field[4 * i + 1]];
      const path = shades[Math.floor(strong * shades.length)];
      path.moveTo(x - dx, y - dy);
      path.lineTo(x + dx, y + dy);
    }
    c.lineCap = "round";
    c.lineWidth = Math.max(1, 0.35 * reach);
    shades.forEach((path, i) => {
      c.strokeStyle = fade(colors.muted, 0.14 + (0.76 * i) / (shades.length - 1));
      c.stroke(path);
    });
  }

  function draw() {
    view.clear();
    const [w, h] = TABLE;
    if (filings.checked) drawFilings();
    view.polygon([[-w, -h, 0], [w, -h, 0], [w, h, 0], [-w, h, 0]], { stroke: colors.muted, width: 1.5, lift: -1 });
    const half = (SCENES[kind.value].balls - 1) * RADIUS;
    places.forEach(([x, y, , ax, ay], i) => {
      drawMagnet(view, [x, y], Math.atan2(ay, ax), RADIUS, half, { held: held?.magnet === i });
      const [fx, fy, , alone] = pulls[i] ?? [0, 0, 0, false];
      const force = Math.hypot(fx, fy);
      // One more centimeter for ten times the force, from one millinewton on.
      const size = clamp(1.2 * Math.log10(force / 1e-3), 0, 5) / (force || 1);
      if (alone && size * force > 0.3) view.arrow([x, y, 0], [size * fx, size * fy, 0], colors.s3, 3, 2);
    });
    if (held && !held.keys) {
      const [x, y, , ax, ay] = places[held.magnet];
      view.line([x + held.along * ax, y + held.along * ay, 0], held.target, colors.ink, 1.5, { dash: [4, 4], lift: 3 });
      view.dot(held.target, 4, colors.ink, { lift: 3 });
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
        // Magnets that touch hold each other, so their arrows would only hide them.
        const touching = scene.touches();
        pulls = groups(scene.pulls(), 3).map((f, i) => [...f, !touching[i]]);
        dirty = true;
        const gap = scene.jumpGap();
        numbers.set({
          jump: gap < 0.05 ? "They never jump" : gap > 99 ? "Any gap" : `${digits(gap, 2)} cm`,
          pull: `${digits(scene.strongestPull()[0], 2)} N`,
          touching: `${scene.touching()} of ${places.length}`,
          time: `${watch.value.toFixed(1)} ms`,
        });
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
