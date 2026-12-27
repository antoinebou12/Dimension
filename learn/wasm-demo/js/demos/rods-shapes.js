// What a rod remembers: a spring, a rubber rod, and a wire that stays bent. The free end can be pulled.

import { View, colors, draggable } from "../view.js";
import { algorithm, caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { RUBBER, RodScene } from "../rod-scene.js";

const FRAME = 1 / 60;
const degrees = (x) => `${Math.round((180 / Math.PI) * x)}°`;

/** The spring: its width, the height of a round, the number of rounds and the pieces of each. */
const COIL = { wide: 0.04, rise: 0.012, rounds: 5, pieces: 16, radius: 0.004 };
/** Force for each meter: G d⁴ / (8 D³ n). */
const SPRING = ((RUBBER[0] / (2 * (1 + RUBBER[1]))) * (2 * COIL.radius) ** 4) / (8 * COIL.wide ** 3 * COIL.rounds);

const KINDS = {
  spring: {
    name: "Spring",
    look: { target: [0, -0.09, 0], fit: [0.16, 0.14], yaw: 0.3, pitch: 0.12 },
    text: "The rod is at rest as a coil. When you pull it, it hardly bends: the rod twists around itself. That is why the formula for springs has the shear modulus G in it.",
    code: [["*let mut* rod = Rod::coil([wide, rise], [rounds, pieces], radius, rubber);", "at rest in this shape"]],
    make: (RodLab) => RodLab.coil(COIL.wide, COIL.rise, COIL.rounds, COIL.pieces, COIL.radius, RUBBER),
  },
  rubber: {
    name: "Rubber",
    look: { target: [-0.02, 0.085, 0], fit: [0.2, 0.155], yaw: 0.2, pitch: 0.25 },
    text: "The rod is at rest when it is straight. Pull the orange ball somewhere, and let go: it always swings back.",
    code: [["*let mut* rod = Rod::straight(long, pieces, radius, rubber);", "yield_stress: f64::INFINITY"]],
    make: (RodLab) => RodLab.straight(0.26, 36, 0.004, RUBBER),
  },
  wire: {
    name: "Soft wire",
    look: { target: [-0.02, 0.085, 0], fit: [0.2, 0.155], yaw: 0.2, pitch: 0.25 },
    text: "The same rod, but it yields. Bend it by the orange ball, and let go: it springs back a little and keeps the rest. A small bend is still forgotten.",
    code: [["*let mut* rod = Rod::straight(long, pieces, radius, wire);", "yield_stress: 3e4"]],
    make: (RodLab) => RodLab.straight(0.26, 36, 0.004, [RUBBER[0], RUBBER[1], RUBBER[2], 3e4]),
  },
};

export function mount(root, { RodLab }) {
  const pick = choice(root, "Kind of rod", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "wire", () => restart());
  const canvas = stage(root, "A rod that is held at one end. You can pull its free end.");
  const view = new View(canvas, KINDS.wire.look);
  const solids = new Solids(view);
  const bar = controls(root);
  const pull = bar.slider("Pull at the end", { min: 0, max: 0.2, step: 0.02, value: 0.1, format: (v) => `${v} N` });
  const flex = bar.button("Bend it to a hook", () => bend());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { now: "Bent now", rest: "Bent at rest", long: "Longer by", formula: "By the formula" });
  const say = caption(root);
  const code = h("div");
  root.append(code);
  let scene, target, last, start, hook;

  draggable(view, () => (scene ? [{ at: scene.points()[last], move: (place) => ((target = place), (hook = 0)) }] : []));
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => (target = null));

  function restart() {
    const { make, look, text, code: lines } = KINDS[pick.value];
    scene?.free();
    const lab = make(RodLab);
    scene = new RodScene(lab, solids, 0.004);
    last = scene.count - 1;
    lab.setWorld(0, 3, true);
    lab.hold(0, [0, 0, 0]);
    lab.hold(1, [0, 0, 0]);
    lab.grip(0, [0, 0, 0]);
    Object.assign(view, look);
    view.resize();
    [target, hook] = [null, 0];
    start = scene.points()[last][1];
    const coil = pick.value === "spring";
    pull.input.parentElement.hidden = !coil;
    flex.hidden = coil;
    for (const name of ["now", "rest", "long", "formula"]) root.querySelector(`[data-value="${name}"]`).parentElement.hidden = coil === (name === "now" || name === "rest");
    say(text);
    code.replaceChildren();
    algorithm(code, lines.map((line) => [0, ...line]));
  }

  /** A hand turns the free end by 200 degrees, and lets go. */
  function bend() {
    hook = 1.2;
  }

  /** All angles between the pieces, added up. */
  function angle() {
    let sum = 0;
    const points = scene.points();
    const ways = points.slice(1).map((p, i) => Math.atan2(p[1] - points[i][1], p[0] - points[i][0]));
    for (let i = 1; i < ways.length; i++) sum += Math.abs(((ways[i] - ways[i - 1] + 3 * Math.PI) % (2 * Math.PI)) - Math.PI);
    return sum;
  }

  function step() {
    const { lab } = scene;
    if (target) scene.lead(last, target, FRAME);
    else lab.hold(last);
    if (hook > 0) hook -= FRAME;
    lab.grip(last - 1, hook > 0 ? [0, 0, 3] : pick.value === "spring" ? [0, 0, 0] : undefined);
    lab.pull(last, [0, pick.value === "spring" ? -pull.value : 0, 0]);
    lab.step(FRAME);
  }

  function draw() {
    view.clear();
    solids.draw([scene.item(pick.value === "wire" ? colors.shape : colors.s1)]);
    const points = scene.points();
    view.dot(points[0], 6, colors.ink, { lift: 1 });
    view.dot(points[last], 7, colors.s2, { lift: 1 });
    if (pick.value === "spring" && pull.value) view.arrow(points[last], [0, -0.3 * pull.value, 0], colors.ink, 2, 1);
    view.flush();
  }

  restart();
  return {
    redraw: draw,
    frame() {
      step();
      draw();
      numbers.set({
        now: degrees(angle()),
        rest: degrees(scene.lab.restAngle()),
        long: `${digits(100 * (start - scene.points()[last][1]), 3)} cm`,
        formula: `${digits((100 * pull.value) / SPRING, 3)} cm`,
      });
    },
  };
}
