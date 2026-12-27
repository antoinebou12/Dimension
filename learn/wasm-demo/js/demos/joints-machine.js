// Machines with many joints: a crank with a piston, a drive shaft, gears with a screw, a chain and a puppet.

import { View, colors } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { JointScene, gap, pin, pullable } from "../joint-scene.js";
import { Solids } from "../solids.js";
import { ragdoll } from "../ragdoll.js";
import { boltShape, boxShape, circle, diskShape, gearOutline, rodShape } from "../shapes.js";
import { axisAngle, cross, multiply, rotate } from "../math.js";

const FRAME = 1 / 60;
const PI = Math.PI;
const FREE = [-10, 10];
const DOWN = [0, -1, 0];
/** Turns of a mesh: from its z axis up, and from its z axis to the x axis. */
const STANDING = axisAngle([1, 0, 0], -PI / 2);
const ACROSS = axisAngle([0, 1, 0], PI / 2);

/** The crank: its length, the length of the rod, and the height of both. */
const [CRANK, ROD, LEVEL] = [0.2, 0.7, 0.55];
/** The jack: teeth of both wheels, and the way of the platform for each turn of the bolt. */
const [SMALL, LARGE, LEAD] = [12, 36, 0.12];

const percent = (x) => `${(100 * x).toFixed(0)} %`;
const centimeters = (x) => `${(100 * x).toFixed(1)} cm`;

/** Each one builds a machine, and returns what the view needs. */
const MACHINES = {
  crank(scene) {
    const { lab } = scene;
    const frame = scene.box([0, 0.3, -0.11], [0.06, 0.3, 0.05], 0);
    const wheel = scene.box([0, LEVEL, 0], [CRANK + 0.04, 0.05, 0.03], 2, "s2");
    scene.dress(wheel, [
      { mesh: diskShape(circle(CRANK + 0.06, 48), 0.025), color: "s2" },
      { mesh: diskShape(circle(0.03, 16), 0.05), color: "shape", at: [CRANK, 0, 0.05] },
    ]);
    const rod = scene.box([CRANK + ROD / 2, LEVEL, 0.14], [ROD / 2 + 0.03, 0.03, 0.02], 1, "s1");
    const piston = scene.box([CRANK + ROD, LEVEL, 0], [0.12, 0.1, 0.1], 2, "s3");
    scene.box([CRANK + ROD, LEVEL - 0.15, 0], [0.42, 0.03, 0.14], 0);
    const motor = lab.connect(frame, wheel, "hinge", [0, LEVEL, 0], [0, 0, 1], FREE);
    lab.connect(wheel, rod, "hinge", [CRANK, LEVEL, 0.08], [0, 0, 1], FREE);
    lab.connect(rod, piston, "hinge", [CRANK + ROD, LEVEL, 0.12], [0, 0, 1], FREE);
    lab.connect(frame, piston, "slider", [CRANK + ROD, LEVEL, 0], [1, 0, 0], [-2, 2]);
    lab.setMotor(motor, 4, 6);
    return {
      joints: 4, pins: 3, target: [0.42, 0.45, 0], fit: [0.95, 0.55], yaw: -0.15, pitch: 0.22, stiffness: 100,
      text: "A motor turns the orange crank with 4 rad/s. The blue rod turns the circle into a line, as in an engine. If you hold the piston, the motor is too weak and has to wait.",
      name: "Piston",
      measure() {
        const angle = lab.reading(motor);
        const place = CRANK * Math.cos(angle) + Math.sqrt(ROD ** 2 - (CRANK * Math.sin(angle)) ** 2);
        return [scene.places()[piston].at[0], place].map(centimeters);
      },
    };
  },
  shaft(scene, { bend }) {
    const { lab } = scene;
    const angle = (bend * PI) / 180;
    const second = [Math.cos(angle), Math.sin(angle), 0];
    const at = (way, share) => [way[0] * share, LEVEL + way[1] * share, 0];
    const wheel = (color, side) => [
      { mesh: rodShape(0.36, 0.035), color },
      { mesh: diskShape(gearOutline(6, 0.17, 0.05), 0.03), color, at: [0.33 * side, 0, 0], turn: ACROSS },
    ];
    const frame = scene.box([-0.36, 0.22, 0], [0.05, 0.22, 0.08], 0);
    scene.dress(frame, [{ mesh: boxShape([0.05, 0.28, 0.08]), color: "shape", at: [0, 0.06, 0] }]);
    const post = at(second, 0.36);
    scene.box([post[0], post[1] / 2, 0], [0.05, post[1] / 2 + 0.05, 0.08], 0);
    const first = scene.rod([at([1, 0, 0], -0.75), at([1, 0, 0], -0.03)], 0.035, 2, "s2");
    const last = scene.rod([at(second, 0.03), at(second, 0.75)], 0.035, 2, "s1");
    // Each shaft holds one arm of the cross between them. Both arms stay at a right angle.
    const side = bend ? [0, 0, 1] : [0, 1, 0];
    const arm = (body, end, way) => {
      const [w, ...axis] = scene.places()[body].turn;
      const [x, y, z] = rotate([w, ...axis.map((k) => -k)], way);
      return { mesh: rodShape(0.075, 0.016), color: "s3", at: [end, 0, 0], turn: axisAngle(cross([1, 0, 0], [x, y, z]), Math.acos(x)) };
    };
    scene.dress(first, [...wheel("s2", -1), arm(first, 0.39, side)]);
    scene.dress(last, [...wheel("s1", 1), arm(last, -0.39, cross(second, side))]);
    const input = lab.connect(frame, first, "hinge", at([1, 0, 0], -0.36), [1, 0, 0], FREE);
    const output = lab.connect(frame, last, "hinge", post, second, FREE);
    lab.connectSides(first, last, "universal", [0, LEVEL, 0, 0, LEVEL, 0], [1, 0, 0, ...second], [0, 0]);
    lab.setMotor(input, 3, 60);
    let before = null;
    let ratio = 1;
    let formula = 1;
    return {
      joints: 3, pins: 0, target: [0, 0.62, 0], fit: [1, 0.6], yaw: 0.35, pitch: 0.2, stiffness: 100,
      text: "Two shafts with a universal joint between them, the green cross. The orange one turns evenly, and the blue one hurries and waits twice in each turn. The larger the bend, the worse it gets. Real cars use two such joints, and the second one repairs what the first one does.",
      name: "Speed of the blue shaft",
      measure() {
        const now = [lab.turned(input), lab.turned(output)];
        if (before && now[0] - before[0] > 1e-4) {
          ratio = (now[1] - before[1]) / (now[0] - before[0]);
          // In the middle of the picture, tan(second) = cos(bend) · tan(first).
          const middle = (now[0] + before[0]) / 2;
          formula = Math.cos(angle) / (1 - (Math.sin(angle) * Math.sin(middle)) ** 2);
        }
        before = now;
        return [ratio, formula].map(percent);
      },
    };
  },
  jack(scene) {
    const { lab } = scene;
    const [a, b] = [0.1, (0.1 * LARGE) / SMALL];
    const frame = scene.box([-0.1, 0.05, 0], [0.55, 0.05, 0.4], 0);
    scene.dress(frame, [
      { mesh: boxShape([0.55, 0.05, 0.4]), color: "shape" },
      ...[-1, 1].map((side) => ({ mesh: diskShape(circle(0.025, 16), 0.55), color: "shape", at: [0.1, 0.6, 0.3 * side], turn: STANDING })),
    ]);
    const small = scene.box([-a - b, 0.17, 0], [a, 0.04, a], 1, "s2");
    scene.dress(small, [{ mesh: diskShape(gearOutline(SMALL, a, 0.04), 0.04), color: "s2", turn: STANDING }]);
    const large = scene.box([0, 0.17, 0], [b, 0.04, b], 6, "s1");
    // Half a tooth further, so that a tooth meets a gap.
    const shifted = multiply(axisAngle([0, 1, 0], PI / LARGE), STANDING);
    scene.dress(large, [
      { mesh: diskShape(gearOutline(LARGE, b, 0.04), 0.03), color: "s1", turn: shifted },
      { mesh: boltShape(0.05, 0.5, LEAD), color: "s1", at: [0, 0.48, 0], turn: STANDING },
    ]);
    const platform = scene.box([0, 0.5, 0], [0.24, 0.03, 0.36], 5, "s3");
    const drive = lab.connect(frame, small, "hinge", [-a - b, 0.17, 0], [0, 1, 0], FREE);
    const slow = lab.connect(frame, large, "hinge", [0, 0.17, 0], [0, 1, 0], FREE);
    lab.connect(large, platform, "screw", [0, 0.5, 0], [0, 1, 0], [-0.25, 0.4, LEAD]);
    lab.connect(frame, platform, "slider", [0, 0.5, 0], [0, 1, 0], [-1, 1]);
    lab.mesh(drive, slow, -SMALL / LARGE);
    let way = 1;
    return {
      joints: 4, pins: 0, target: [-0.05, 0.55, 0], fit: [0.9, 0.62], yaw: 0.45, pitch: 0.32, stiffness: 100,
      text: `The motor turns the small wheel, and the large one makes one turn for three of it. The bolt on it lifts the green platform by ${100 * LEAD} cm in each turn. So a weak motor lifts a heavy load, only slowly.`,
      name: "Platform",
      before() {
        const high = scene.places()[platform].at[1];
        if (high > 0.86) way = -1;
        if (high < 0.32) way = 1;
        lab.setMotor(drive, 22 * way, 3);
      },
      measure() {
        const turns = lab.turned(drive) / (2 * PI);
        return [scene.places()[platform].at[1], 0.5 + (turns * LEAD * SMALL) / LARGE].map(centimeters);
      },
    };
  },
  chain(scene) {
    const { lab } = scene;
    let before = scene.box([0, 1.95, 0], [0.2, 0.05, 0.2], 0);
    const long = 0.13;
    for (let i = 0; i < 12; i++) {
      const top = 1.9 - i * long;
      const link = scene.rod([[0, top - 0.02, 0], [0, top - long + 0.02, 0]], 0.03, 0.2, i % 2 ? "s1" : "s3");
      lab.connect(before, link, "ball", [0, top, 0], DOWN, [0, PI]);
      before = link;
    }
    const weight = scene.ball([0, 1.9 - 12 * long - 0.1, 0], 0.1, 1);
    lab.connect(before, weight, "ball", [0, 1.9 - 12 * long, 0], DOWN, [0, PI]);
    for (let i = 1; i < 14; i++) lab.kick(i, [(3 * i) / 13, 0, 0], [0, 0, 0]);
    return {
      joints: 13, pins: 0, feels: true, target: [0, 1.05, 0], fit: [1.35, 1.0], yaw: 0.35, pitch: 0.12, stiffness: 100,
      text: "Twelve links and a ball, connected with ball joints. Each joint only knows its two neighbors, so a pull has to travel through the chain. Take fewer small steps and watch the largest gap grow.",
    };
  },
  puppet(scene) {
    const { lab } = scene;
    const beam = scene.box([0, 2.08, 0], [0.25, 0.03, 0.08], 0);
    const { chest, head, joints } = ragdoll(scene, 0.12);
    lab.connectSides(beam, head, "distance", [0, 2.05, 0, 0, 1.76, 0], [...DOWN, ...DOWN], [0, 0.29]);
    lab.kick(chest, [1.2, 0, 1.0], [0, 2, 0]);
    return {
      joints: joints + 1, pins: 0, feels: true, string: joints, target: [0, 1.06, 0], fit: [1.35, 1.1], yaw: 0.5, pitch: 0.1, stiffness: 800,
      text: "A puppet on a string. Neck, shoulders and hips have a cone and a limit for the twist. Elbows and knees are hinges that only bend to one side. Pull a foot, and try what happens when the parts do not feel each other.",
    };
  },
};

const NAMES = [["crank", "Crank and piston"], ["shaft", "Drive shaft"], ["jack", "Gears and screw"], ["chain", "Chain"], ["puppet", "Puppet"]];

export function mount(root, { JointLab }) {
  const machine = choice(root, "Machine", NAMES, "crank", () => restart());
  const canvas = stage(root, "A machine with joints. Pull it with the pointer, or drag beside it to turn the view.", "tall");
  const say = caption(root);
  const bar = controls(root);
  const steps = bar.slider("Small steps in each picture", { min: 1, max: 40, value: 20 }, () => {
    scene.lab.setSteps(steps.value, 0.1);
    worst = 0;
  });
  const bend = bar.slider("Bend of the shaft", { min: 0, max: 60, step: 5, value: 35, format: (v) => `${v}°` }, () => machine.value === "shaft" && restart());
  const feels = bar.toggle("The parts feel each other", true, () => scene.lab.setSelfCollision(feels.checked));
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { joints: "Joints", error: "Largest gap at a joint", worst: "Largest gap so far", piston: "Measured", formula: "By geometry", time: "Computing time for a picture" });
  const measured = ["piston", "formula"].map((name) => root.querySelector(`[data-value="${name}"]`));
  const view = new View(canvas, { fit: [1, 0.6] });
  const solids = new Solids(view);
  const watch = new Stopwatch();
  let scene = null;
  let info = null;
  let worst = 0;

  function restart() {
    scene?.free();
    scene = new JointScene(JointLab, solids);
    info = MACHINES[machine.value](scene, { bend: bend.value });
    scene.lab.setSteps(steps.value, 0.1);
    scene.lab.ignoreOverlaps();
    scene.lab.setSelfCollision(Boolean(info.feels) && feels.checked);
    feels.parentElement.hidden = !info.feels;
    bend.input.parentElement.hidden = machine.value !== "shaft";
    measured.forEach((cell) => (cell.parentElement.hidden = !info.measure));
    Object.assign(view, { target: info.target, fit: info.fit, yaw: info.yaw, pitch: info.pitch });
    view.resize();
    say(info.text);
    if (info.name) measured[0].previousSibling.textContent = info.name;
    worst = 0;
    watch.value = 0;
  }

  function draw() {
    view.clear();
    view.floor(1.25, 0.25);
    scene.draw(view);
    for (let i = 0; i < info.pins; i++) {
      const flat = scene.lab.place(i);
      pin(view, [...flat.subarray(0, 3)], [...flat.subarray(3, 6)], 0.05);
    }
    if (info.string != null) {
      const ends = scene.lab.jointPoints(info.string);
      view.line([...ends.subarray(0, 3)], [...ends.subarray(3, 6)], colors.ink, 2, { lift: 20 });
    }
    view.flush();
  }

  pullable(view, () => scene, 200);
  restart();
  return {
    redraw: () => draw(),
    frame() {
      info.before?.();
      watch.run(() => scene.lab.step(FRAME));
      const error = scene.lab.largestError();
      worst = Math.max(worst, error);
      const [piston, formula] = info.measure?.() ?? ["", ""];
      numbers.set({ joints: info.joints, error: gap(error), worst: gap(worst), time: `${digits(watch.value, 2)} ms`, piston, formula });
      draw();
      view.dirty = false;
    },
  };
}
