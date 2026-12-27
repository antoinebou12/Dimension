// One joint at a time, with the motions that it allows.

import { View, colors, fade } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, millimeters, readouts, stage } from "../ui.js";
import { JointScene, pin, pullable } from "../joint-scene.js";
import { add, rotate, scale, axisAngle } from "../math.js";

const FRAME = 1 / 60;
const PIN = [0, 1, 0];
const SLOPE = -0.35;
const RAIL = [Math.cos(SLOPE), Math.sin(SLOPE), 0];
const signed = (n) => String(Math.round(n)).replace("-", "−");
const degrees = (radians) => `${signed((180 / Math.PI) * radians)}°`;

const KINDS = {
  ball: {
    name: "Ball", free: "3 turns", limit: 60, motor: false, reading: "Angle to the middle of the cone",
    text: "A ball joint keeps two points together, like a shoulder. The body can turn in every direction, up to the edge of the cone.",
  },
  hinge: {
    name: "Hinge", free: "1 turn", limit: 60, motor: true, reading: "Angle",
    text: "A hinge also keeps two axes parallel, like at a door. One turn is left. The orange lines show the limits, and the motor turns the arm against its weight.",
  },
  slider: {
    name: "Slider", free: "1 way", limit: 50, motor: true, reading: "Distance",
    text: "A slider lets the body move along one axis, like a drawer, and stops every turn. The orange marks show the limits, and the motor pushes the box up the rail.",
  },
  fixed: {
    name: "Fixed", free: "none", limit: 0, motor: false, reading: "Angle between the two boxes",
    text: "A fixed joint stops every motion between the two boxes, so they swing like one body. The hook above them is a ball joint.",
  },
};

export function mount(root, { JointLab }) {
  const kind = choice(root, "Joint", Object.entries(KINDS).map(([id, k]) => [id, k.name]), "hinge", () => restart());
  const canvas = stage(root, "A box that hangs on a joint. Pull it with the pointer, or drag beside it to turn the view.");
  legend(root, [["s1", "Body"], ["shape", "Fixed in space"], ["s2", "Joint and its limits"]]);
  const say = caption(root);
  const bar = controls(root);
  const limit = bar.slider("Limit", { min: 0, max: 170, step: 5, value: 60, format: (v) => (kind?.value === "slider" ? `${v} cm` : `${v}°`) }, () => settings());
  const speed = bar.slider("Motor", { min: -4, max: 4, step: 0.5, value: 0, format: (v) => (v ? `${v} ${kind?.value === "slider" ? "× 25 cm/s" : "rad/s"}` : "off") }, () => settings());
  bar.button("Give it a push", () => push());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { free: "Free motions", reading: "Angle or distance", error: "Gap at the joint", time: "Computing time for a picture" });
  const view = new View(canvas, { target: [0, 0.92, 0], fit: [1.1, 0.78], yaw: 0.5, pitch: 0.2 });
  const watch = new Stopwatch();
  let scene = null;
  let joint = 0;

  function restart() {
    scene?.free();
    scene = new JointScene(JointLab);
    const { limit: start, motor, text } = KINDS[kind.value];
    limit.input.max = kind.value === "slider" ? 60 : 170;
    limit.value = start;
    speed.value = 0;
    limit.input.disabled = kind.value === "fixed";
    speed.input.disabled = !motor;
    const { lab } = scene;
    if (kind.value === "ball") {
      const hook = scene.box([0, 1.12, 0], [0.15, 0.08, 0.15], 0);
      const rod = scene.box([0, 0.68, 0], [0.06, 0.26, 0.06], 2);
      joint = lab.connect(hook, rod, "ball", PIN, [0, -1, 0], [0, 1]);
    } else if (kind.value === "hinge") {
      const post = scene.box([-0.16, 0.95, 0], [0.08, 0.2, 0.15], 0);
      const arm = scene.box([0.34, 1, 0], [0.28, 0.04, 0.14], 2);
      joint = lab.connect(post, arm, "hinge", PIN, [0, 0, 1], [0, 0]);
    } else if (kind.value === "slider") {
      const wall = scene.box([-0.85, 1 - 0.85 * Math.tan(SLOPE), 0], [0.05, 0.25, 0.25], 0);
      const box = scene.box(PIN, [0.13, 0.1, 0.14], 2);
      joint = lab.connect(wall, box, "slider", PIN, RAIL, [0, 0]);
    } else {
      const hook = scene.box([0, 1.12, 0], [0.15, 0.08, 0.15], 0);
      const rod = scene.box([0, 0.7, 0], [0.05, 0.24, 0.05], 1);
      const foot = scene.box([0.2, 0.4, 0], [0.25, 0.06, 0.12], 1);
      lab.connect(hook, rod, "ball", PIN, [0, -1, 0], [0, Math.PI]);
      joint = lab.connect(rod, foot, "fixed", [0, 0.46, 0], [0, -1, 0], [0, 0]);
    }
    say(text);
    settings();
    push();
  }

  function settings() {
    const size = kind.value === "slider" ? limit.value / 100 : (limit.value * Math.PI) / 180;
    scene.lab.setLimits(joint, -size, size);
    if (KINDS[kind.value].motor) scene.lab.setMotor(joint, speed.value * (kind.value === "slider" ? 0.25 : 1), speed.value ? 40 : 0);
    limit.value = limit.value;
    speed.value = speed.value;
  }

  function push() {
    if (kind.value === "slider") scene.lab.kick(1, scale(RAIL, -1.5), [0, 0, 0]);
    else if (kind.value === "hinge") scene.lab.kick(1, [0, 0.34 * 3, 0], [0, 0, 3]);
    // The first body around the hook, with the speed that fits its turn.
    else scene.lab.kick(1, [0.32 * 3.5, 0, 0.32 * 2.5], [-2.5, 0, 3.5]);
  }

  /** What the joint allows, drawn around it. */
  function drawFreedom() {
    const flat = scene.lab.place(joint);
    const [place, axis, own] = [0, 3, 6].map((k) => [...flat.subarray(k, k + 3)]);
    const size = (limit.value * Math.PI) / 180;
    if (kind.value === "hinge") {
      pin(view, place, axis, 0.2);
      const at = (angle) => add(place, scale([Math.cos(angle), Math.sin(angle), 0], 0.72));
      const arc = Array.from({ length: 41 }, (_, i) => at(-size + (size * i) / 20));
      view.polygon([place, ...arc], { fill: fade(colors.s2, 0.1), lift: -5 });
      view.path(arc, colors.s2, 1.5, { lift: -4 });
      for (const end of [-size, size]) view.line(place, at(end), colors.s2, 2, { lift: -4 });
    } else if (kind.value === "slider") {
      const half = limit.value / 100;
      view.line(add(PIN, scale(RAIL, -0.95)), add(PIN, scale(RAIL, 0.95)), colors.shape, 6, { lift: -5 });
      for (const end of [-half, half]) {
        const p = add(PIN, scale(RAIL, end));
        const up = [-RAIL[1] * 0.14, RAIL[0] * 0.14, 0];
        view.line(add(p, scale(up, -1)), add(p, up), colors.s2, 4, { lift: -4 });
      }
      view.line(add(PIN, scale(RAIL, -half)), add(PIN, scale(RAIL, half)), colors.s2, 2, { lift: -4 });
    } else if (kind.value === "ball") {
      pin(view, place);
      const side = rotate(axisAngle([0, 0, 1], size), axis);
      const rim = Array.from({ length: 49 }, (_, i) => add(place, scale(rotate(axisAngle(axis, (i * Math.PI) / 24), side), 0.6)));
      view.path(rim, colors.s2, 1.5);
      for (let i = 0; i < 48; i += 6) view.line(place, rim[i], fade(colors.s2, 0.45), 1);
      view.line(place, add(place, scale(own, 0.6)), colors.s2, 2, { lift: 20 });
    } else {
      pin(view, place, [1, 0, 0], 0.08);
    }
  }

  function draw() {
    view.clear();
    view.floor(1.25, 0.25);
    drawFreedom();
    scene.draw(view);
    view.flush();
    const reading = scene.lab.reading(joint);
    numbers.set({
      free: KINDS[kind.value].free,
      reading: kind.value === "slider" ? `${signed(100 * reading)} cm` : degrees(reading),
      error: millimeters(scene.lab.largestError()),
      time: `${digits(watch.value, 2)} ms`,
    });
  }

  pullable(view, () => scene);
  restart();
  return {
    redraw: () => draw(),
    frame() {
      watch.run(() => scene.lab.step(FRAME));
      draw();
      view.dirty = false;
    },
  };
}
