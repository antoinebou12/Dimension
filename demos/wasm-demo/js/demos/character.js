// A character in a small playground: stairs, slopes, loose boxes and a lift.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { WorldScene, clock } from "../world-scene.js";
import { keys, onGround, pad } from "../keys.js";
import { iconButton } from "../icons.js";
import { add, axisAngle, dot, scale } from "../math.js";

const DT = 1 / 60;
const START = [0, 0.92, 3.4];
const SPEED = 3;
const LEAP = 4.5;
const RISE = 0.2;
const STATES = ["In the air", "Walks", "Slides down"];
/** Where it walks alone. A third number above 0 is a jump on the way there. */
const TOUR = [[-3.6, 2.2], [-3.6, -2.2], [-1.2, -2.6], [1.0, -2.6], [1.0, -0.4], [1.0, 1.4], [3.4, 1.6], [3.4, -0.8], [3.4, 2.8, 1], [0.2, 3.2]];

export function mount(root, { WorldLab }) {
  const kind = choice(root, "Kind of character", [["sweeps", "Looks ahead"], ["body", "Is a body"]], "sweeps", () => load());
  const canvas = stage(root, "A character that walks over stairs, slopes and past boxes. Use the arrow keys, or W, A, S and D, and the space bar to jump.", "tall");
  const held = keys(canvas);
  pad(canvas, held, {
    up: ["arrow-up", "Away"], left: ["arrow-left", "Left"], down: ["arrow-down", "Closer"], right: ["arrow-right", "Right"], space: ["leap", "Jump"],
  });
  const say = caption(root);
  const numbers = readouts(root, { state: "Now", slope: "Slope below", speed: "Speed", bumps: "Things in its way" });
  const bar = controls(root);
  const slope = bar.slider("Steepest slope", { min: 10, max: 75, step: 5, value: 45, format: (v) => `${v}°` }, () => tune());
  const height = bar.slider("Highest step", { min: 0, max: 60, step: 5, value: 30, format: (v) => `${v} cm` }, () => tune());
  iconButton(bar, "again", "Start again", () => load());
  const view = new View(canvas, { target: [0, 0.7, 0.2], fit: [5.4, 3.1], yaw: 0.5, pitch: 0.55 });
  const scene = new WorldScene(view, { low: [-6, 0, -6], high: [6, 3.6, 6], tiles: 1, soft: 0.12 });
  const due = clock(DT);
  let lift = 0;
  let time = 0;
  let facing = 0;
  let jumped = false;
  let goal = 0;
  let stuck = 0;
  let trail = [];
  let state = [];
  let dirty = true;

  function load() {
    scene.load(new WorldLab());
    scene.floor();
    // Stairs up to a platform, and a slope down on its other side.
    for (let i = 0; i < 5; i++) scene.add("box", [0.7, (RISE * (i + 1)) / 2, 0.2], [-3.6, (RISE * (i + 1)) / 2, 0.6 - 0.4 * i]);
    scene.add("box", [0.7, 0.5, 1.0], [-3.6, 0.5, -2.4]);
    const ramp = (at, angle, long, wide) => scene.add("box", [long, 0.05, wide], at, { turn: axisAngle([0, 0, 1], angle) });
    ramp([-1.9, 0.44, -2.6], -0.5, 1.12, 0.7);
    // Too steep to walk on.
    scene.add("box", [0.9, 0.05, 1.1], [1.0, 0.75, -4.0], { turn: axisAngle([1, 0, 0], 1.05), color: mix(colors.shape, colors.s2, 0.35) });
    const loose = (at, half, mass, color) => scene.add("box", half, at, { mass, color, friction: 0.5 });
    loose([1.0, 0.25, 0.4], [0.25, 0.25, 0.25], 8, "s1");
    loose([0.6, 0.2, -1.3], [0.2, 0.2, 0.2], 5, "s1");
    loose([1.45, 0.2, -1.2], [0.2, 0.2, 0.2], 5, "s1");
    loose([-1.3, 0.4, 1.4], [0.4, 0.4, 0.4], 400, "seq-1");
    lift = scene.add("box", [0.8, 0.08, 0.8], [3.4, 0.08, -0.8], { color: "s3" });
    scene.add("box", [0.8, 0.6, 0.6], [3.4, 0.6, -2.4]);
    scene.lab.addWalker(START, kind.value === "body");
    // The character is drawn on its own, also if it is a body.
    scene.dress(null);
    [time, facing, goal, stuck, trail] = [0, Math.PI, 0, 0, []];
    held.release();
    tune();
    state = scene.lab.walker();
    say(kind.value === "body"
      ? "This one is a real capsule in the simulation that cannot fall over. The boxes push back, and a motor moves it. But it knows no steps: each edge is a wall for it."
      : "This one has no body. Before each step, it asks the world with a sweep what is in its way, and slides along it. It climbs the stairs because it also looks one step higher.");
  }

  function tune() {
    scene.lab.tuneWalker((Math.PI / 180) * slope.value, height.value / 100);
    dirty = true;
  }

  /** The wish of the user, or of the tour until the user takes over. */
  function wish() {
    if (held.used) return onGround(view, held.side("left", "right"), held.side("down", "up"));
    const [x, z] = TOUR[goal];
    const way = [x - state[0], 0, z - state[2]];
    const far = Math.hypot(...way);
    stuck += DT;
    if (far < 0.25 || stuck > 6) [goal, stuck] = [(goal + 1) % TOUR.length, 0];
    return scale(way, 1 / Math.max(far, 0.4));
  }

  function step() {
    time += DT;
    // The lift goes up and down.
    const speed = 0.6 * 0.9 * Math.sin(0.9 * time);
    scene.lab.kick(lift, [0, speed, 0], [0, 0, 0]);
    const way = scale(wish(), SPEED);
    const leap = held.used ? held.held("space") && !jumped : TOUR[goal][2] === 1 && stuck >= 0.7 && stuck - DT < 0.7;
    jumped = held.held("space");
    scene.lab.walk(way, leap ? LEAP : 0, DT);
    scene.lab.step(DT);
    state = scene.lab.walker();
    if (Math.hypot(...way) > 0.3) {
      const turn = Math.atan2(way[0], way[2]) - facing;
      facing += 0.2 * Math.atan2(Math.sin(turn), Math.cos(turn));
    }
    if (state[1] < -5) load();
    trail.push([state[0], state[1] - 0.88, state[2]]);
    if (trail.length > 260) trail.shift();
    dirty = true;
  }

  function draw() {
    const at = [...state.subarray(0, 3)];
    const turn = axisAngle([0, 1, 0], facing);
    const nose = add(at, [0.27 * Math.sin(facing), 0.55, 0.27 * Math.cos(facing)]);
    const extra = [
      { mesh: scene.part("capsule", [0.3, 0.6]), at, turn, color: colors.s2 },
      { mesh: scene.part("box", [0.17, 0.07, 0.07]), at: nose, turn, color: mix(colors.ink, colors.stage, 0.1) },
    ];
    view.clear();
    for (let i = 3; i < trail.length; i += 3) view.line(trail[i - 3], trail[i], mix(colors.stage, colors.s2, 0.6 * (i / trail.length)), 2, { lift: -900 });
    const bumps = scene.lab.walkerBumps();
    for (let i = 0; i < bumps.length; i += 9) {
      const [point, normal] = [[...bumps.subarray(i + 3, i + 6)], [...bumps.subarray(i + 6, i + 9)]];
      view.arrow(point, scale(normal, 0.6), colors.s3, 3, 1e3);
      view.dot(point, 4, colors.s3, { lift: 1e3 });
    }
    scene.render({ extra });
    view.flush();
    const ground = [...state.subarray(7, 10)];
    const angle = state[6] ? (180 / Math.PI) * Math.acos(Math.min(1, dot(ground, [0, 1, 0]))) : NaN;
    const speed = Math.hypot(state[3], state[5]);
    numbers.set({
      state: STATES[state[6]], slope: Number.isNaN(angle) ? "–" : `${Math.round(angle)}°`, speed: `${digits(speed < 0.01 ? 0 : speed, 2)} m/s`,
      bumps: kind.value === "body" ? "–" : String(bumps.length / 9),
    });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
