// A flat arm with three links: exact rings, and the directions that the hand can have.

import { caption, controls, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, fade, mix } from "../view.js";

const DEG = 180 / Math.PI;
const FULL = Math.PI - 1e-6;

export function mount(root, { flatRings, flatDirections, flatPose }) {
  const view = new View(stage(root, "A flat arm with three links and the rings that its hand reaches", "tall"), { fit: [2.3, 2.05], flat: true });
  legend(root, [["s1", "The hand can point anywhere"], ["low", "It can point in some directions"], ["s2", "Possible places of the wrist"]]);
  const say = caption(root);
  const bar = controls(root);
  const meters = (v) => `${v.toFixed(2)} m`;
  const change = () => ((dirty = true), settle());
  const lengths = [["Upper arm", 0.8], ["Forearm", 0.6], ["Hand", 0.3]].map(([name, value]) => bar.slider(name, { min: 0.1, max: 1, step: 0.01, value, format: meters }, change));
  const flip = bar.toggle("Elbow on the other side", false, change);
  const sweep = bar.toggle("Turn the hand", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  const numbers = readouts(root, { far: "Distance from the base", range: "Directions of the hand" });

  let tip = [1.12, 0.62];
  /** Angle between the hand and the line from the base to the tip. */
  let bend = 0.4;
  let way = 1;
  let dirty = true;

  const sizes = () => lengths.map((slider) => slider.value);
  const line = () => Math.atan2(tip[1], tip[0]);
  const range = () => flatDirections(...sizes(), Math.hypot(...tip));

  /** Moves the hand to the closest direction that is possible. */
  function settle() {
    const [low, high] = range();
    if (low === undefined) return;
    const turned = Math.atan2(Math.sin(bend), Math.cos(bend));
    bend = (Math.sign(turned) || 1) * Math.min(high, Math.max(low, Math.abs(turned)));
  }

  draggable(view, () => {
    const angle = line() + bend;
    const wrist = [tip[0] - sizes()[2] * Math.cos(angle), tip[1] - sizes()[2] * Math.sin(angle), 0];
    return [
      { at: [...tip, 0], reach: 26, move: ([x, y]) => {
        // Not past the edge, so that there is always a pose.
        const [low, high] = flatRings(...sizes());
        const far = Math.hypot(x, y) || 1e-6;
        const kept = Math.min(high - 1e-6, Math.max(low + 1e-6, far));
        tip = [(x * kept) / far, (y * kept) / far];
        settle();
        dirty = true;
      } },
      { at: wrist, reach: 26, move: ([x, y]) => {
        sweep.checked = false;
        bend = Math.atan2(tip[1] - y, tip[0] - x) - line();
        settle();
        dirty = true;
      } },
    ];
  });

  function ring([low, high], color) {
    const [x, y, , k] = view.project([0, 0, 0]);
    view.push(-1e5, (c) => {
      c.beginPath();
      c.arc(x, y, high * k, 0, 2 * Math.PI);
      c.arc(x, y, low * k, 0, 2 * Math.PI, true);
      c.fillStyle = color;
      c.fill("evenodd");
    });
  }

  function draw() {
    view.clear();
    const [reach, ...best] = pairs(flatRings(...sizes()));
    const [, , hand] = sizes();
    ring(reach, mix(colors.stage, colors.low, 0.28));
    for (const one of best) ring(one, mix(colors.stage, colors.s1, 0.42));

    const [low, high] = range();
    const center = [...tip, 0];
    const on = (angle, radius) => [tip[0] - radius * Math.cos(line() + angle), tip[1] - radius * Math.sin(line() + angle), 0];
    const arc = (from, to, radius) => Array.from({ length: 49 }, (_, i) => on(from + ((to - from) * i) / 48, radius));
    view.path(arc(-Math.PI, Math.PI, hand), fade(colors.muted, 0.7), 1.2, { dash: [3, 5], lift: 1 });
    if (low !== undefined)
      for (const side of [1, -1]) {
        view.polygon([center, ...arc(side * low, side * high, hand)], { fill: fade(colors.s2, 0.22), lift: 1 });
        view.path(arc(side * low, side * high, hand), colors.s2, 4, { lift: 2 });
      }

    const pose = flatPose(...sizes(), ...tip, line() + bend, flip.checked ? -1 : 1);
    if (pose.length) {
      const joints = [[0, 0, 0]];
      let angle = 0;
      pose.forEach((turn, i) => {
        angle += turn;
        joints.push([joints[i][0] + sizes()[i] * Math.cos(angle), joints[i][1] + sizes()[i] * Math.sin(angle), 0]);
      });
      const bone = mix(colors.shape, colors.ink, 0.3);
      for (let i = 0; i < 3; i++) view.capsule(joints[i], joints[i + 1], 0.045, i === 2 ? colors.s2 : bone);
      joints.slice(0, 3).forEach((p) => view.dot(p, 6, colors.ink, { lift: 5 }));
    }
    view.dot(center, 9, colors.s3, { lift: 6 });
    view.flush();

    const degrees = (v) => `${Math.round(v * DEG)}°`;
    const all = low === 0 && high > FULL;
    numbers.set({
      far: `${Math.hypot(...tip).toFixed(2)} m`,
      range: low === undefined ? "none" : all ? "all 360°" : `${Math.round(2 * (high - low) * DEG)}° of 360°`,
    });
    if (low === undefined) say("The arm does not get there.");
    else if (all) say("The whole circle of the wrist lies where the first two links can reach. So the hand can come from every direction.");
    else say(`The hand has to point ${low > 1e-9 ? `at least ${degrees(low)}` : ""}${low > 1e-9 && high < FULL ? " and " : ""}${high < FULL ? `at most ${degrees(high)}` : ""} away from the line that leads from the base to its tip.`);
  }

  settle();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (sweep.checked && !view.busy) {
        const [low, high] = range();
        if (low !== undefined) {
          bend += way * 0.9 * dt;
          if (low === 0 && high > FULL) bend = Math.atan2(Math.sin(bend), Math.cos(bend));
          else {
            const size = Math.abs(bend);
            const gone = size > high || size < low;
            if (gone) {
              settle();
              way = -way;
            }
          }
          dirty = true;
        }
      }
      if (!dirty && !view.dirty) return;
      draw();
      dirty = false;
      view.dirty = false;
    },
  };
}

function pairs(flat) {
  const out = [];
  for (let i = 0; i < flat.length; i += 2) out.push([flat[i], flat[i + 1]]);
  return out;
}
