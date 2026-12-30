// Balls that dent drink cans. A click shoots at the place under the pointer, and a drag turns the view.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";
import { ClothSkin, sphere } from "../cloth-skin.js";
import { Solids, solid } from "../solids.js";
import { boxShape, circle, diskShape } from "../shapes.js";
import { add, axisAngle, clamp, cross, mulAdd, normalize, rotate, sub } from "../math.js";

const [AROUND, RADIUS, HEIGHT] = [30, 0.033, 0.113];
/** The bench: half of its sides and the height of its top. */
const BENCH = [0.17, 0.012, 0.055];
const TOP = 0.085;
const FENCE = 0.75;
const HOME = { target: [0, 0.2, 0], fit: [0.24, 0.24] };
/** Milliseconds of computing for each picture. */
const BUDGET = 10;
/** Seconds of the world for each second on the screen: while the ball flies, in the hit, and at most afterwards. */
const PACE = { flight: 1 / 10, hit: 1 / 400, later: 1 / 100, free: 1 / 2 };
/** This much flow is drawn in the full color. */
const MUCH = 0.03;
/** Young's modulus, Poisson's ratio, density, thickness, yield stress and hardening. */
const KINDS = {
  metal: { name: "Aluminium: plastic", numbers: [70e9, 0.33, 2720, 1e-4, 280e6, 400e6], color: "shape" },
  rubber: { name: "Hard rubber: elastic", numbers: [0.5e9, 0.4, 1200, 5e-4, Infinity, 0], color: "muted" },
};
const PLACES = [3, 2, 1].flatMap((count, row) =>
  Array.from({ length: count }, (_, i) => [0.071 * (i - (count - 1) / 2), TOP + row * HEIGHT, 0]));

export function mount(root, { CanRange }) {
  const pick = choice(root, "Material of the cans", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "metal", () => restart());
  const canvas = stage(root, "Drink cans on a bench. Click on one to shoot a ball at it", "tall");
  const view = new View(canvas, { ...HOME, yaw: 0.42, pitch: 0.3 });
  const solids = new Solids(view);
  const bar = controls(root);
  const speed = bar.slider("Speed", { min: 2, max: 30, value: 14, format: (v) => `${v} m/s (${Math.round(3.6 * v)} km/h)` });
  const mass = bar.slider("Ball", { min: 10, max: 60, step: 5, value: 30, format: (v) => `${v} g` });
  iconButton(bar, "throw", "Shoot at the next can", () => shoot(nextCan()));
  iconButton(bar, "again", "New cans", () => restart());
  const numbers = readouts(root, { ball: "Ball before and after", plastic: "Bent the metal for good", elastic: "Waits in the wall", motion: "Can flies away", dent: "Dent: deepest and now", pace: "Slow motion" });
  const say = caption(root);
  const chart = lineChart(root, { title: "Where the energy of the ball goes", x: "Milliseconds since the ball touches the can", y: "Energy", height: 210, format: (v) => `${digits(v, 3)} J` });
  const bench = boxShape(BENCH);
  const leg = boxShape([0.008, (TOP - 2 * BENCH[1]) / 2, 0.04]);
  const tab = tabShape();
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let lab, skins, ball, state, aimed;

  function restart() {
    skins?.flatMap((skin) => skin.meshes).forEach((mesh) => solids.free(mesh));
    lab?.free();
    lab = new CanRange(new Float64Array(PLACES.flat()), AROUND, new Float64Array(KINDS[pick.value].numbers));
    lab.setShelf(new Float64Array([-BENCH[0], TOP - 2 * BENCH[1], -BENCH[2], BENCH[0], TOP, BENCH[2]]));
    lab.setRoom(new Float64Array([-FENCE, 0, -FENCE, FENCE, 1.4, FENCE]));
    const triangles = lab.triangles();
    skins = PLACES.map((_, i) => new Can(triangles, lab.positions(i)));
    if (ball) solids.free(ball.mesh);
    ball = null;
    aimed = null;
    state = { phase: "ready", pace: 1, real: 1, clock: 0, debt: 0, tried: new Set() };
    chart.update({ series: [{ name: "Ball", color: "s1", points: [[0, 0], [5, 0]] }] });
  }

  /** The next can that stands and was no target of the button yet. */
  function nextCan() {
    const middles = PLACES.map((_, i) => lab.middle(i));
    let i = middles.findIndex((m, i) => !state.tried.has(i) && m[1] > TOP);
    if (i < 0) i = middles.findIndex((m) => m[1] > TOP);
    if (i < 0) {
      restart();
      return PLACES[0].map((x, k) => x + (k === 1 ? HEIGHT / 2 : 0));
    }
    state.tried.add(i);
    return [...middles[i]];
  }

  /** `target` is a place in the world. The ball comes from the left of the person who looks, who so sees into the dent. */
  function shoot(target) {
    const eye = add(HOME.target, view.fromView([0, 0, 5 * HOME.fit[0]]));
    const way = rotate(axisAngle([0, 1, 0], -0.6), normalize(sub(eye, target)));
    const from = mulAdd(target, way, 0.6).map((x, k) => clamp(x, k === 1 ? 0.05 : -0.7, 0.7));
    const kilograms = mass.value / 1000;
    const radius = Math.cbrt((3 * kilograms) / (4 * Math.PI * 7850)); // of steel
    lab.shoot(new Float64Array(from), new Float64Array(target), speed.value, kilograms, radius);
    if (ball) solids.free(ball.mesh);
    ball = { mesh: sphere(radius, 12, 24) };
    Object.assign(state, { phase: "flight", debt: 0, curve: [], deepest: 0, can: null });
  }

  function target(event) {
    const { origin, direction } = view.ray(event);
    const hit = lab.aim(new Float64Array(origin), new Float64Array(direction));
    return hit.length ? [...hit.subarray(1)] : null;
  }

  let down = null;
  canvas.addEventListener("pointerdown", (e) => (down = [e.clientX, e.clientY]));
  canvas.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "touch") aimed = target(e);
    canvas.style.cursor = aimed ? "crosshair" : "";
  });
  canvas.addEventListener("pointerleave", () => (aimed = null));
  canvas.addEventListener("pointerup", (e) => {
    if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) < 6) shoot(target(e) ?? view.unproject(e));
    down = null;
  });

  function advance(dt) {
    const hit = lab.isHit();
    if (hit && state.phase === "flight") Object.assign(state, { phase: "hit", can: lab.firstHit() });
    if (!hit && state.phase === "hit") Object.assign(state, { phase: "after", pace: PACE.later });
    if (state.phase === "flight") state.pace = PACE.flight;
    else if (state.phase === "hit") state.pace = PACE.hit;
    else state.pace = hit ? PACE.later : Math.min(PACE.free, state.pace * Math.exp(2.5 * dt));
    state.debt += state.pace * dt;
    const start = performance.now();
    const clock = state.clock;
    while (state.debt > 0 && performance.now() - start < BUDGET && lab.isHit() === hit) {
      const time = lab.advance(state.debt, 10);
      state.debt -= time;
      state.clock += time;
      if (state.phase === "hit") record();
    }
    // The world waits for a slow computer, so the real pace can be lower than the wanted one.
    const real = clamp((state.clock - clock) / Math.max(dt, 1e-3), 1e-5, 1);
    state.real = state.phase === state.before ? state.real * (real / state.real) ** 0.1 : real;
    state.before = state.phase;
    state.debt = Math.min(state.debt, state.pace * dt);
  }

  function record() {
    const { curve } = state;
    const [, own, motion, elastic, plastic] = lab.energies();
    if (!curve.length) state.start = state.clock;
    state.deepest = Math.max(state.deepest, lab.dent(state.can));
    const time = 1000 * (state.clock - state.start);
    if (!curve.length || time - curve.at(-1).time > 0.05) curve.push({ time, own, motion, elastic, plastic });
  }

  /** In the hit, the view comes closer, and goes back when the can is on its way. */
  function look(dt) {
    const near = !calm && (state.phase === "hit" || (state.phase === "after" && state.pace < 0.12));
    const goal = near ? { target: lab.middle(state.can), fit: [0.085, 0.085] } : HOME;
    const share = 1 - Math.exp(-5 * dt);
    view.target = view.target.map((x, k) => x + share * (goal.target[k] - x));
    view.fit = view.fit.map((x, k) => x * (goal.fit[k] / x) ** share);
    view.scale = Math.min(view.width / (2 * view.fit[0]), view.height / (2 * view.fit[1]));
    view.far = 5 * Math.max(...view.fit);
  }

  function draw() {
    view.clear();
    view.floor(FENCE, 0.15);
    const metal = colors[KINDS[pick.value].color];
    const wood = mix(colors.muted, colors.stage, 0.45);
    const paint = mix(colors.s3, colors.stage, 0.25);
    const items = skins.flatMap((can) => [
      { mesh: can.meshes[0], color: metal, core: colors.s2 },
      { mesh: can.meshes[1], color: paint, core: colors.s2 },
      { mesh: tab, ...can.lid(), color: metal },
    ]);
    items.push({ mesh: bench, place: [0, TOP - BENCH[1], 0], color: wood });
    for (const x of [-0.13, 0.13]) items.push({ mesh: leg, place: [x, (TOP - 2 * BENCH[1]) / 2, 0], color: wood });
    if (ball) items.push({ mesh: ball.mesh, place: [...lab.ball().subarray(0, 3)], color: colors.s1 });
    solids.draw(items, { shadows: true });
    if (aimed && !lab.isHit()) crosshair(aimed);
    view.flush();
  }

  function crosshair(place) {
    const [x, y] = view.project(place);
    view.push(1e3, (c) => {
      for (const [color, width] of [[colors.stage, 5], [colors.s1, 2]]) {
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
    const { phase, curve, deepest, can } = state;
    const joules = (x) => `${digits(Math.max(0, x), x < 0.01 ? 1 : 3)} J`;
    if (phase === "ready") {
      numbers.set({ ball: "–", plastic: "–", elastic: "–", motion: "–", dent: "–", pace: "–" });
      say("Click or tap on a can to shoot at it. Drag to look around.");
      return;
    }
    const [before, own, motion, elastic, plastic] = lab.energies();
    const dent = can == null ? 0 : lab.dent(can);
    const mm = (x) => (1000 * x).toFixed(1);
    numbers.set({
      ball: phase === "flight" ? joules(before) : `${joules(before)} → ${joules(own)}`,
      plastic: joules(plastic),
      elastic: joules(elastic),
      motion: joules(motion),
      dent: can == null ? "–" : `${mm(deepest)} → ${mm(dent)} mm`,
      pace: `${digits(1 / state.real, 2)} times`,
    });
    if (phase === "flight") say(`The ball flies with ${digits(before, 3)} J of energy, ${digits(1 / state.real, 2)} times slower than in reality.`);
    else if (phase === "hit") say(pick.value === "metal"
      ? "The ball pushes the wall in. Orange metal has flowed: here the wall was bent too sharply to spring back."
      : "The ball pushes the wall in, and all of the bend is stored in the rubber, as in a spring.");
    else if (plastic > 1e-4) say(`The dent stays, ${mm(dent)} mm deep. ${digits(plastic, 2)} J went into metal that has flowed, and nobody gets it back. The rest is in the motion of the ball and the can, or became sound.`);
    else say(pick.value === "metal"
      ? `The wall was pushed in by ${mm(deepest)} mm and sprang back. Such a slow ball only bends metal elastically.`
      : `The wall was pushed in by ${mm(deepest)} mm and is as good as new. The bend threw the ball and the can apart, and nothing has flowed.`);
    if (curve.length > 1 && phase === "hit") {
      const line = (name, color, key) => ({ name, color, points: curve.map((p) => [p.time, p[key]]) });
      chart.update({ series: [line("Ball", "s1", "own"), line("Bent for good", "s2", "plastic"), line("Can flies", "s3", "motion"), line("In the wall", "muted", "elastic")] });
    }
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (state.phase !== "ready" && !(state.phase === "after" && state.pace === PACE.free && lab.isStill())) {
        advance(dt);
        const hit = lab.isHit();
        const flowed = (i) => () => (pick.value === "metal" ? lab.flowed(i).map((x) => Math.min(1, Math.sqrt(x / MUCH))) : undefined);
        skins.forEach((skin, i) => skin.follow(lab.positions(i), hit, flowed(i)));
      }
      look(dt);
      draw();
      report();
    },
  };
}

/** A can: bare metal at both ends and a painted wall. Both parts share their points. */
class Can {
  constructor(triangles, positions) {
    const last = positions.length / 3 - 1; // The middle of the lid.
    const height = (v) => positions[3 * v + 1] - positions[3 * last + 1] + HEIGHT;
    const ring = (at, radius) => {
      const found = [];
      for (let v = 0; v <= last; v++) {
        const far = Math.hypot(positions[3 * v] - positions[3 * last], positions[3 * v + 2] - positions[3 * last + 2]);
        if (Math.abs(height(v) - at) < 3e-4 && Math.abs(far - radius) < 3e-4) found.push(v);
      }
      return found;
    };
    const painted = [[], []];
    for (let i = 0; i < triangles.length; i += 3) {
      const corners = triangles.subarray(i, i + 3);
      const wall = corners.every((v) => height(v) > 0.0085 && height(v) < HEIGHT - 0.01);
      painted[Number(wall)].push(...corners);
    }
    this.none = new Float32Array(last + 1);
    this.shares = this.none;
    this.meshes = painted.map((part) => new ClothSkin(new Uint32Array(part), positions, { half: 0.0003 }));
    const rims = [ring(HEIGHT, 0.0265), ring(0.009, RADIUS), ring(HEIGHT - 0.0105, RADIUS)];
    const along = (rim) => rim.flatMap((a, i) => [a, rim[(i + 1) % rim.length]]);
    // Printed stripes, so that one sees the shape of a dent.
    const stripes = [];
    for (let v = rims[1][0] + 2 * AROUND; v < rims[2][0]; v += 2 * AROUND) stripes.push(Array.from({ length: AROUND }, (_, i) => v + i));
    this.ends = [rims, stripes].map((rings) => rings.flatMap(along));
    this.corners = [last, rims[0][0], rims[0][Math.round(rims[0].length / 4)]];
    this.move(positions);
  }

  move(positions) {
    this.positions = positions;
    this.meshes.forEach((mesh, k) => {
      mesh.move(positions, this.shares);
      mesh.lines = new Float32Array(this.ends[k].flatMap((v) => [...positions.subarray(3 * v, 3 * v + 3)]));
    });
  }

  /** Takes over new positions if there are any. `shares` is only asked for in a hit. */
  follow(positions, hit, shares) {
    if (positions.every((x, i) => x === this.positions[i])) return;
    if (hit) this.shares = shares() ?? this.none;
    this.move(positions);
  }

  /** Where the lid is, and how it is turned. */
  lid() {
    const [place, a, b] = this.corners.map((v) => [...this.positions.subarray(3 * v, 3 * v + 3)]);
    const x = normalize(sub(a, place));
    const y = normalize(cross(sub(b, place), x));
    return { place, turn: quaternion([x, y, cross(x, y)]) };
  }
}

/** The turn that brings the three axes to these directions. */
function quaternion([x, y, z]) {
  const parts = [x[0] + y[1] + z[2], x[0] - y[1] - z[2], y[1] - x[0] - z[2], z[2] - x[0] - y[1]];
  const most = parts.indexOf(Math.max(...parts));
  const size = 2 * Math.sqrt(1 + parts[most]);
  const [i, j, k] = [y[2] - z[1], z[0] - x[2], x[1] - y[0]].map((v) => v / size);
  const [xy, xz, yz] = [x[1] + y[0], x[2] + z[0], y[2] + z[1]].map((v) => v / size);
  return [[size / 4, i, j, k], [i, size / 4, xy, xz], [j, xy, size / 4, yz], [k, xz, yz, size / 4]][most];
}

/** The rim of the lid and the tab that opens it, with the middle of the lid at the origin. */
function tabShape() {
  const points = [];
  const triangles = [];
  const put = (shape, place) => {
    triangles.push(...shape.triangles.map((v) => v + points.length));
    points.push(...shape.points.map(place));
  };
  const [around, sides] = [48, 12];
  const rim = circle(1, around).flatMap(([x, z]) => circle(0.0013, sides).map(([out, up]) => [(0.0266 + out) * x, 0.0004 + up, (0.0266 + out) * z]));
  const strip = Array.from({ length: around * sides }, (_, k) => {
    const [i, j] = [Math.floor(k / sides), k % sides];
    const at = (a, b) => ((a % around) * sides) + (b % sides);
    return [at(i, j), at(i, j + 1), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
  }).flat();
  put({ points: rim, triangles: strip }, (p) => p);
  const oval = circle(0.0075, 24).map(([x, z]) => [1.45 * x, z]);
  put(diskShape(oval, 0.0005), ([x, z, y]) => [x + 0.002, y + 0.0012, -z]);
  put(diskShape(circle(0.0022, 16), 0.0004), ([x, z, y]) => [x - 0.003, y + 0.002, -z]);
  return solid(points, triangles);
}
