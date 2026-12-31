// One arm with a weight at its end, and four ways to drive the hinge that holds it.

import { View, colors, fade } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { WorldScene, clock } from "../world-scene.js";
import { pullable } from "../joint-scene.js";
import { add, scale } from "../math.js";

const DT = 1 / 60;
const PIN = [0, 1.15, 0];
const ARM = 0.5;
const [ARM_MASS, SECONDS] = [2, 6];
const G = 9.81;
const degrees = (v) => `${String(Math.round((180 / Math.PI) * v)).replace("-", "−")}°`;
const MODES = {
  off: { name: "Off", text: "Nothing drives the hinge. The arm swings down and back and forth, and only its weight moves it." },
  friction: { name: "Friction", text: "The hinge is rusty. It never pushes, it only holds against turning, up to its largest torque. A light arm stays where you leave it." },
  speed: { name: "Speed", text: "The motor wants a speed, whatever the angle. When the weight needs more than its largest torque, the motor stalls or even turns back." },
  servo: { name: "Servo", text: "A servo wants an angle. It pulls like a spring with a damper, so it slows down before it arrives, and it comes back when you pull it away." },
};

export function mount(root, { WorldLab }) {
  const mode = choice(root, "Drive", Object.entries(MODES).map(([id, { name }]) => [id, name]), "servo", () => change());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, right));
  const canvas = stage(left, "An arm on a hinge with a weight at its end. Pull it with the pointer.");
  const chart = lineChart(right, { title: "The last seconds", x: "Seconds ago", y: "Degrees", height: 220 });
  const numbers = readouts(right, { angle: "Angle", torque: "Torque", need: "To hold it" });
  const say = caption(root);
  const bar = controls(root);
  const goal = bar.slider("Wanted angle", { min: -90, max: 90, step: 5, value: 45, format: (v) => `${v}°`.replace("-", "−") }, () => change());
  const speed = bar.slider("Wanted speed", { min: -4, max: 4, step: 0.5, value: 2, format: (v) => `${v} rad/s`.replace("-", "−") }, () => change());
  const most = bar.slider("Largest torque", { min: 0, max: 120, step: 5, value: 80, format: (v) => `${v} N·m` }, () => change());
  const hertz = bar.slider("Stiffness", { min: 1, max: 12, step: 1, value: 6, format: (v) => `${v} swings/s` }, () => change());
  const ratio = bar.slider("Damping", { min: 0, max: 2, step: 0.1, value: 1, format: (v) => String(v) }, () => change());
  const weight = bar.slider("Weight", { min: 0.5, max: 10, step: 0.5, value: 4, format: (v) => `${v} kg` }, () => load());
  const view = new View(canvas, { target: [0.15, 1.05, 0], fit: [1.75, 1.25], yaw: 0.35, pitch: 0.22 });
  const scene = new WorldScene(view, { low: [-2.4, 0, -2.4], high: [2.4, 2.5, 2.4], tiles: 4, soft: 0.2 });
  const due = clock(DT);
  let joint = 0;
  let line = [];
  let state = [];
  let time = 0;
  let turned = 0;
  let last = 0;
  let dirty = true;
  pullable(view, () => scene, 400);

  function load() {
    scene.load(new WorldLab());
    scene.floor();
    const post = scene.add("box", [0.09, 0.6, 0.12], [0, 0.6, -0.2]);
    const arm = scene.add("box", [ARM, 0.045, 0.05], add(PIN, [ARM, 0, 0]), { mass: ARM_MASS });
    const half = 0.045 * Math.cbrt(weight.value) + 0.05;
    const end = scene.add("box", [half, half, half], add(PIN, [2 * ARM, 0, 0]), { mass: weight.value, color: "s2" });
    joint = scene.lab.connect(arm, post, "hinge", PIN, [0, 0, 1], []);
    scene.lab.connect(end, arm, "fixed", add(PIN, [2 * ARM, 0, 0]), [1, 0, 0], []);
    [line, time, turned, last] = [[], 0, 0, 0];
    change();
  }

  function change() {
    const id = mode.value;
    const target = id === "servo" ? (Math.PI / 180) * goal.value : speed.value;
    scene.lab.setDrive(joint, id, target, hertz.value, ratio.value, most.value);
    for (const [slider, on] of [[goal, id === "servo"], [speed, id === "speed"], [most, id !== "off"], [hertz, id === "servo"], [ratio, id === "servo"]]) {
      slider.input.closest(".control").hidden = !on;
    }
    say(MODES[id].text);
    dirty = true;
  }

  function step() {
    scene.lab.step(DT);
    time += DT;
    state = scene.lab.jointState(joint);
    // Counts full turns, too.
    let change = state[3] - last;
    if (change > Math.PI) change -= 2 * Math.PI;
    if (change < -Math.PI) change += 2 * Math.PI;
    turned += change;
    last = state[3];
    line.push([time, turned]);
    while (line[0][0] < time - SECONDS) line.shift();
    dirty = true;
  }

  /** A curved arrow around the hinge as long as the torque is strong. */
  function drawTorque(torque) {
    const size = Math.max(-1, Math.min(1, torque / 100)) * 1.6;
    if (Math.abs(size) < 0.04) return;
    const at = (angle) => add(PIN, scale([Math.cos(angle), Math.sin(angle), 0], 0.3));
    const arc = Array.from({ length: 25 }, (_, i) => at(last + Math.sign(size) * 0.2 + (size * i) / 24));
    view.path(arc.slice(0, -2), colors.s3, 4, { lift: 1e3 });
    const [a, b] = arc.slice(-2);
    const way = b.map((v, k) => v - a[k]);
    view.arrow(a, scale(way, 0.09 / Math.hypot(...way)), colors.s3, 4, 1e3);
  }

  function draw() {
    const id = mode.value;
    const torque = state[12] ?? 0;
    view.clear();
    if (id === "servo") {
      const angle = (Math.PI / 180) * goal.value;
      const end = add(PIN, scale([Math.cos(angle), Math.sin(angle), 0], 2 * ARM));
      view.line(PIN, end, fade(colors.s2, 0.8), 2, { dash: [6, 5], lift: 900 });
      view.dot(end, 5, colors.s2, { lift: 901 });
    }
    drawTorque(torque);
    view.dot(PIN, 5, colors.ink, { lift: 1001 });
    scene.render();
    view.flush();
    const need = G * Math.abs(Math.cos(last)) * (ARM_MASS * ARM + weight.value * 2 * ARM);
    numbers.set({ angle: degrees(turned), torque: `${digits(Math.abs(torque), 2)} N·m`, need: `${digits(need, 2)} N·m` });
    const points = line.filter((_, i) => i % 3 === 0).map(([t, angle]) => [t - time, (180 / Math.PI) * angle]);
    const series = [{ name: "Angle", color: "s1", points }];
    if (id === "servo") series.push({ name: "Wanted", color: "s2", points: [[-SECONDS, goal.value], [0, goal.value]] });
    chart.update({ series });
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
