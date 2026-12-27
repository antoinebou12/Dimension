// Machines with many joints: a crank with a piston, a chain and a puppet.

import { View, colors } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, millimeters, readouts, stage } from "../ui.js";
import { JointScene, pin, pullable } from "../joint-scene.js";

const FRAME = 1 / 60;
const [CRANK, ROD, LEVEL] = [0.2, 0.7, 0.55];
const PI = Math.PI;

/** Each one builds a machine, and returns what the view needs. */
const MACHINES = {
  crank(scene) {
    const { lab } = scene;
    const frame = scene.box([0, 0.3, -0.11], [0.06, 0.3, 0.05], 0);
    const wheel = scene.box([0, LEVEL, 0], [CRANK + 0.04, 0.05, 0.03], 2, "s2");
    const rod = scene.box([CRANK + ROD / 2, LEVEL, 0.14], [ROD / 2 + 0.03, 0.03, 0.02], 1, "s1");
    const piston = scene.box([CRANK + ROD, LEVEL, 0], [0.12, 0.1, 0.1], 2, "s3");
    scene.box([CRANK + ROD, LEVEL - 0.15, 0], [0.42, 0.03, 0.14], 0);
    const motor = lab.connect(frame, wheel, "hinge", [0, LEVEL, 0], [0, 0, 1], [-10, 10]);
    lab.connect(wheel, rod, "hinge", [CRANK, LEVEL, 0.08], [0, 0, 1], [-10, 10]);
    lab.connect(rod, piston, "hinge", [CRANK + ROD, LEVEL, 0.12], [0, 0, 1], [-10, 10]);
    lab.connect(frame, piston, "slider", [CRANK + ROD, LEVEL, 0], [1, 0, 0], [-2, 2]);
    lab.setMotor(motor, 4, 6);
    return {
      motor, piston, target: [0.42, 0.45, 0], fit: [0.95, 0.55], yaw: -0.15, pitch: 0.22, stiffness: 100,
      text: "A motor turns the orange crank with 4 rad/s. The blue rod turns the circle into a line, as in an engine. If you hold the piston, the motor is too weak and has to wait.",
    };
  },
  chain(scene) {
    const { lab } = scene;
    let before = scene.box([0, 1.95, 0], [0.2, 0.05, 0.2], 0);
    const long = 0.13;
    for (let i = 0; i < 12; i++) {
      const top = 1.9 - i * long;
      const link = scene.box([0, top - long / 2, 0], [i % 2 ? 0.045 : 0.015, long / 2 - 0.006, i % 2 ? 0.015 : 0.045], 0.2);
      lab.connect(before, link, "ball", [0, top, 0], [0, -1, 0], [0, PI]);
      before = link;
    }
    const weight = scene.ball([0, 1.9 - 12 * long - 0.1, 0], 0.1, 1);
    lab.connect(before, weight, "ball", [0, 1.9 - 12 * long, 0], [0, -1, 0], [0, PI]);
    for (let i = 1; i < 14; i++) lab.kick(i, [(3 * i) / 13, 0, 0], [0, 0, 0]);
    return {
      target: [0, 1.05, 0], fit: [1.35, 1.0], yaw: 0.35, pitch: 0.12, stiffness: 100,
      text: "Twelve links and a ball, connected with ball joints. Each joint only knows its two neighbors, so a pull has to travel through the chain. Take fewer small steps and watch the largest gap grow.",
    };
  },
  puppet(scene) {
    const { lab } = scene;
    const down = [0, -1, 0];
    const hook = scene.box([0, 1.85, 0], [0.25, 0.03, 0.08], 0);
    const torso = scene.box([0, 1.0, 0], [0.16, 0.24, 0.09], 12);
    const head = scene.ball([0, 1.4, 0], 0.12, 3);
    lab.connect(torso, head, "ball", [0, 1.26, 0], [0, 1, 0], [0, 0.6]);
    const string = scene.box([0, 1.67, 0], [0.006, 0.14, 0.006], 0.2, "shape");
    lab.connect(hook, string, "ball", [0, 1.81, 0], down, [0, PI]);
    lab.connect(string, head, "ball", [0, 1.52, 0], down, [0, PI]);
    for (const side of [-1, 1]) {
      const arm = scene.box([0.23 * side, 1.06, 0], [0.04, 0.13, 0.04], 2, "s3");
      lab.connect(torso, arm, "ball", [0.19 * side, 1.2, 0], down, [0, 2.2]);
      const hand = scene.box([0.23 * side, 0.79, 0], [0.035, 0.13, 0.035], 1, "s3");
      lab.connect(arm, hand, "hinge", [0.23 * side, 0.925, 0], [1, 0, 0], [-2.4, 0]);
      const thigh = scene.box([0.09 * side, 0.57, 0], [0.055, 0.17, 0.06], 5, "s3");
      lab.connect(torso, thigh, "ball", [0.09 * side, 0.75, 0], down, [0, 1.1]);
      const shin = scene.box([0.09 * side, 0.21, 0], [0.045, 0.17, 0.05], 3, "s3");
      lab.connect(thigh, shin, "hinge", [0.09 * side, 0.39, 0], [1, 0, 0], [0, 2.4]);
    }
    lab.kick(torso, [1.5, 0, 1.2], [0, 2, 0]);
    return {
      target: [0, 0.95, 0], fit: [1.3, 0.98], yaw: 0.5, pitch: 0.1, stiffness: 800,
      text: "A puppet with ball joints at the neck, the shoulders and the hips. Elbows and knees are hinges with limits, so they only bend to one side. Pull a foot.",
    };
  },
};

export function mount(root, { JointLab }) {
  const machine = choice(root, "Machine", [["crank", "Crank and piston"], ["chain", "Chain"], ["puppet", "Puppet"]], "crank", () => restart());
  const canvas = stage(root, "A machine with joints. Pull it with the pointer, or drag beside it to turn the view.", "tall");
  const say = caption(root);
  const bar = controls(root);
  const steps = bar.slider("Small steps in each picture", { min: 1, max: 40, value: 20 }, () => {
    scene.lab.setSteps(steps.value, 0.1);
    worst = 0;
  });
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { joints: "Joints", error: "Largest gap at a joint", worst: "Largest gap so far", piston: "Piston", formula: "Piston by geometry", time: "Computing time for a picture" });
  const view = new View(canvas, { fit: [1, 0.6] });
  const watch = new Stopwatch();
  let scene = null;
  let info = null;
  let joints = 0;
  let worst = 0;

  function restart() {
    scene?.free();
    scene = new JointScene(JointLab);
    info = MACHINES[machine.value](scene);
    scene.lab.setSteps(steps.value, 0.1);
    joints = { crank: 4, chain: 13, puppet: 11 }[machine.value];
    Object.assign(view, { target: info.target, fit: info.fit, yaw: info.yaw, pitch: info.pitch });
    view.resize();
    say(info.text);
    worst = 0;
    watch.value = 0;
  }

  function draw() {
    view.clear();
    view.floor(1.25, 0.25);
    scene.draw(view);
    for (let i = 0; i < joints; i++) {
      const flat = scene.lab.place(i);
      const [place, axis] = [[...flat.subarray(0, 3)], [...flat.subarray(3, 6)]];
      if (machine.value === "crank" && i < 3) pin(view, place, axis, 0.05);
      else if (machine.value === "puppet") view.dot(place, 3.5, colors.s2, { lift: 20 });
    }
    view.flush();
  }

  pullable(view, () => scene, 200);
  restart();
  return {
    redraw: () => draw(),
    frame() {
      watch.run(() => scene.lab.step(FRAME));
      const error = scene.lab.largestError();
      worst = Math.max(worst, error);
      const values = { joints, error: millimeters(error), worst: millimeters(worst), time: `${digits(watch.value, 2)} ms`, piston: "not here", formula: "not here" };
      if (info.piston != null) {
        const angle = scene.lab.reading(info.motor);
        const place = CRANK * Math.cos(angle) + Math.sqrt(ROD ** 2 - (CRANK * Math.sin(angle)) ** 2);
        values.piston = `${(100 * scene.places()[info.piston].at[0]).toFixed(1)} cm`;
        values.formula = `${(100 * place).toFixed(1)} cm`;
      }
      numbers.set(values);
      draw();
      view.dirty = false;
    },
  };
}
