// Four questions about a room full of things: a ray, a sweep, a sweep with a turn, and an overlap.

import { View, colors } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { WorldScene } from "../world-scene.js";
import { add, axisAngle, multiply, scale, sub } from "../math.js";

const HAND = [0, 0.75, 2.6];
const PLANK = [0.42, 0.1, 0.14];
const FAR = 7;
const KINDS = {
  ray: { name: "Ray", text: "A ray asks for the first thing on a line. It is the cheapest question, but it flies through every gap, however narrow." },
  sweep: { name: "Sweep", text: "A sweep asks the same for a whole shape. The plank stops where it first touches something, also with a corner." },
  turning: { name: "Sweep with a turn", text: "Here the plank also turns on its way. Its ends move along curves, and the sweep follows them." },
  overlap: { name: "Overlap", text: "An overlap does not move at all. It lists everything that the plank would touch at this one place." },
};

export function mount(root, { WorldLab }) {
  const kind = choice(root, "Question", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "turning", () => (dirty = true));
  const canvas = stage(root, "A plank that flies into a room with boxes, a ball and a pole. Point at something to aim.", "tall");
  const say = caption(root);
  const numbers = readouts(root, { hit: "First hit", way: "Free way", more: "Things touched" });
  const bar = controls(root);
  const turns = bar.slider("Turns on the way", { min: 0, max: 3, step: 0.1, value: 1, format: (v) => String(v) }, () => (dirty = true));
  const view = new View(canvas, { target: [0, 0.55, -0.3], fit: [3.3, 1.9], yaw: 0.42, pitch: 0.4 });
  const scene = new WorldScene(view, { low: [-4, 0, -4], high: [4, 2.6, 4], tiles: 2, soft: 0.2 }).load(new WorldLab());
  const names = new Map();
  const put = (name, ...of) => names.set(scene.add(...of), name);
  names.set(scene.floor(), "The floor");
  put("The crate", "box", [0.35, 0.35, 0.35], [-1.5, 0.35, -0.6], { turn: axisAngle([0, 1, 0], 0.4) });
  put("The ball", "ball", [0.4], [0.15, 0.4, -1.3]);
  put("The pole", "cylinder", [0.8, 0.09, 0.09], [0.75, 0.8, 0.1]);
  put("The pole", "cylinder", [0.8, 0.09, 0.09], [1.3, 0.8, 0.1]);
  put("The ramp", "box", [0.6, 0.06, 0.9], [2.1, 0.4, -1.2], { turn: axisAngle([1, 0, 0], 0.4) });
  put("The log", "capsule", [0.18, 0.5], [-0.5, 0.18, 0.5], { turn: axisAngle([0, 0, 1], Math.PI / 2) });
  put("The wall", "box", [3, 0.8, 0.08], [0, 0.8, -2.5]);
  let aim = null;
  let time = 0;
  let dirty = true;

  // A ray from the eye tells what is under the pointer.
  canvas.addEventListener("pointermove", (e) => {
    if (e.buttons && e.pointerType === "mouse") return;
    const { origin, direction } = view.ray(e);
    const hit = scene.lab.sweep("ray", [], origin, [], scale(direction, 4), [0, 0, 0]);
    if (!hit.length) return;
    aim = [hit[2], Math.max(hit[3], 0.2), hit[4]];
    dirty = true;
  });
  canvas.addEventListener("pointerleave", () => (aim = null));

  function draw() {
    const id = kind.value;
    // Without a pointer, the hand looks around by itself.
    const goal = aim ?? [2.1 * Math.sin(0.35 * time), 0.5 + 0.2 * Math.sin(0.9 * time), -0.6];
    const to = sub(goal, HAND);
    const size = Math.hypot(...to);
    const way = scale(to, (id === "overlap" ? size : FAR) / size);
    const start = axisAngle([0, 1, 0], Math.atan2(-to[2], to[0]) - 0.5 * Math.PI);
    const angle = id === "turning" ? 2 * Math.PI * turns.value : 0;
    const spin = [0, angle, 0];
    const pose = (part) => ({ at: add(HAND, scale(way, part)), turn: multiply(axisAngle([0, 1, 0], angle * part), start) });
    const plank = scene.part("box", PLANK);
    const extra = [];
    const touched = new Set();
    let part = 1;
    view.clear();
    if (id === "overlap") {
      const { at, turn } = pose(1);
      scene.lab.overlaps("box", PLANK, at, turn).forEach((body) => touched.add(body));
      extra.push({ mesh: plank, at, turn, color: colors.s1, cover: 0.65 });
      numbers.set({ hit: "–", way: "–", more: touched.size ? [...touched].map((b) => names.get(b)).join(", ") : "nothing" });
    } else {
      const ray = id === "ray";
      const hit = scene.lab.sweep(ray ? "ray" : "box", ray ? [] : PLANK, HAND, ray ? [] : start, way, spin);
      if (hit.length) {
        part = hit[1];
        touched.add(hit[0]);
        const [point, normal] = [[...hit.subarray(2, 5)], [...hit.subarray(5, 8)]];
        view.arrow(point, scale(normal, 0.55), colors.s3, 3, 1e3);
        view.dot(point, 5, colors.s2, { lift: 1e3 });
      }
      if (!ray) {
        for (let i = 0; i < 9; i++) extra.push({ mesh: plank, ...pose((part * i) / 9), color: colors.s1, cover: 0.12 + 0.02 * i });
        extra.push({ mesh: plank, ...pose(part), color: colors.s1 });
      }
      view.line(HAND, pose(part).at, colors.s1, ray ? 3 : 1.5, { lift: ray ? 900 : 0 });
      numbers.set({ hit: hit.length ? names.get(hit[0]) : "nothing", way: `${digits(part * FAR, 3)} m`, more: String(touched.size) });
    }
    view.dot(HAND, 6, colors.s1, { lift: 1e3 });
    scene.render({ extra, colorOf: (i) => (touched.has(i) ? colors.s2 : undefined) });
    view.flush();
    turns.input.disabled = id !== "turning";
    say(KINDS[id].text);
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!aim && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
        time += dt;
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
