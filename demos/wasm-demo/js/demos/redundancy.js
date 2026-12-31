// An arm with seven joints holds its hand still and moves its elbow.

import { drawArm, partsOf, rowsOf } from "../arm-parts.js";
import { poseList, direction, drawFrame, up } from "../robot.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, mix } from "../view.js";
import { add, clamp, cross, dot, length, mulAdd, scale, sub } from "../math.js";

const DEG = 180 / Math.PI;
const BALL = 0.11;
/** Radius of the arm around its middle lines. */
const THICK = 0.06;
const SHOULDER = [0, 0, 0.34];
const HAND = 0.126;
const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export function mount(root, { RedundantArm, SerialArm }) {
  const wish = choice(root, "Second task", [["elbow", "Move the elbow"], ["away", "Make room for a ball"], ["middle", "Stay in the middle"], ["nothing", "No second task"]], "elbow", () => offer());
  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div"));
  const view = new View(stage(left, "An arm with seven joints. Drag its elbow, its hand or the ball", "tall"), { target: [0.22, 0.42, 0], fit: [0.78, 0.6], yaw: 0.75, pitch: 0.22 });
  legend(left, [["s2", "Circle of the elbow"], ["s3", "Hand"], ["bad", "Ball"]]);
  right.append(h("p", { class: "units" }, "Joints between their limits"));
  const bars = right.appendChild(h("div", { class: "joint-bars" }));
  const numbers = readouts(right, { error: "The hand is off by", angle: "Elbow", room: "Free space at the ball" });
  const bar = controls(root);
  const swing = bar.toggle("Elbow swings", !calm());
  const circle = bar.toggle("Hand draws a circle", false);
  const roll = bar.toggle("Ball moves", !calm());
  bar.button("Start again", () => begin());
  const say = caption(root);
  /** Only the switches that belong to the second task. */
  const offer = () => {
    swing.parentElement.hidden = wish.value !== "elbow";
    roll.parentElement.hidden = wish.value !== "away";
    dirty = true;
  };

  const rows = rowsOf(new SerialArm("seven"));
  const tracks = rows.map((row, i) => {
    const dot = h("i");
    const text = h("output", { "data-value": `joint-${i + 1}` });
    bars.append(h("div", {}, h("span", {}, String(i + 1)), h("b", {}, dot), text));
    return { dot, text };
  });

  let arm = null;
  let clock = 0;
  let angle = 0;
  let goal = [0, 0, 0];
  let ball = [0.2, -0.3, 0.75];
  /** Where the ball is around the circle of the elbow, and from which side it comes. */
  let from = { angle: 2, side: 1 };
  let facing = [1, 0, 0];
  let error = [0, 0];
  let most = 0;
  let dirty = true;

  function begin() {
    arm?.free();
    arm = new RedundantArm();
    const hand = poseList(arm.frames()).at(-1);
    goal = hand.slice(0, 3);
    facing = direction(hand, [0, 0, 1]);
    [clock, angle, most] = [0, ring().angle, 0];
    from = { angle: 2, side: 1 };
    dirty = true;
  }

  function ring() {
    const c = [...arm.circle()];
    if (!c.length) return null;
    const [middle, axis, high] = [c.slice(0, 3), c.slice(3, 6), c.slice(6, 9)];
    const across = cross(axis, high);
    const at = (t) => mulAdd(mulAdd(middle, high, c[9] * Math.cos(t)), across, c[9] * Math.sin(t));
    return { middle, axis, high, across, radius: c[9], angle: c[10], at };
  }

  /** The arm cannot stretch farther than its bones. */
  function within(place) {
    const wrist = sub(mulAdd(place, facing, -HAND), SHOULDER);
    const far = length(wrist);
    const kept = Math.min(0.74, Math.max(0.35, far));
    return mulAdd(mulAdd(SHOULDER, wrist, kept / (far || 1)), facing, HAND);
  }

  const world = ([x, y, z]) => [x, -z, y];

  draggable(view, () => {
    const frames = poseList(arm.frames());
    const handles = [{ at: up(goal), reach: 30, move: (p) => {
      circle.checked = false;
      goal = within(world(p));
    } }];
    if (wish.value === "away") handles.push({ at: up(ball), reach: 34, move: (p) => {
      roll.checked = false;
      ball = world(p);
    } });
    const now = ring();
    if (wish.value === "elbow" && now) handles.push({ at: up(frames[3].slice(0, 3)), reach: 34, move: (p, e) => {
      swing.checked = false;
      // Where the pointer meets the plane of the circle.
      const { origin, direction: way } = view.ray(e);
      const [eye, along] = [world(origin), world(way)];
      const slope = dot(along, now.axis);
      const hit = Math.abs(slope) > 1e-3 * length(along) ? mulAdd(eye, along, dot(sub(now.middle, eye), now.axis) / slope) : world(p);
      const out = sub(hit, now.middle);
      angle = Math.atan2(dot(out, now.across), dot(out, now.high));
    } });
    return handles;
  });

  /** The ball pushes the elbow to one side, flies over it, and pushes it back from the other one. */
  function chase(dt) {
    const now = ring();
    if (!now) return;
    if (from.side * now.angle < -1.3) from.side = -from.side;
    const next = clamp(now.angle + from.side, -2.7, 2.7);
    from.angle += clamp(next - from.angle, -dt, dt);
    const over = 1 + 1.4 * Math.exp(-(((from.angle - now.angle) / 0.7) ** 2));
    ball = add(now.middle, scale(sub(now.at(from.angle), now.middle), over));
  }

  function step(dt) {
    clock += dt;
    if (wish.value === "elbow" && swing.checked) angle = 1.15 * Math.sin(0.9 * clock);
    if (wish.value === "away" && roll.checked) chase(dt);
    const target = circle.checked ? within(mulAdd(mulAdd(goal, [0, 1, 0], 0.13 * Math.sin(1.4 * clock)), [0, 0, 1], 0.13 * (1 - Math.cos(1.4 * clock)))) : goal;
    arm.moveGoal(...target);
    arm.wish(wish.value, { elbow: [angle], away: [...ball, BALL + THICK] }[wish.value] ?? []);
    // Small steps, so that the hand stays exactly in place.
    const count = Math.max(1, Math.ceil(dt * 240));
    for (let i = 0; i < count; i++) error = [...arm.step(dt / count)];
    most = Math.max(error[0], most * Math.exp(-1.2 * dt));
  }

  function draw() {
    view.clear();
    view.floor(1, 0.2);
    const positions = [...arm.positions()];
    const ranges = arm.ranges();
    const frames = poseList(arm.frames());
    const now = ring();
    if (now) {
      view.path(Array.from({ length: 65 }, (_, i) => up(now.at((2 * Math.PI * i) / 64))), colors.s2, 2, { dash: [5, 5] });
      view.line(up(frames[2].slice(0, 3)), up(frames[5].slice(0, 3)), colors.muted, 1.2, { dash: [3, 5] });
      if (wish.value === "elbow") view.dot(up(now.at(angle)), 5, colors.s2, { lift: 1 });
    }
    // Redder joints are closer to one of their limits.
    const tint = positions.map((at, i) => Math.max(0, (Math.abs(at) / ranges[i] - 0.75) / 0.25));
    const parts = partsOf(frames, rows, positions);
    const body = mix(colors.shape, colors.ink, 0.12);
    // Joints in one place cross each other in the picture, so they share the color of the reddest one.
    const reddest = ({ at }) => Math.max(...tint.filter((_, i) => length(sub(at, parts.joints[i].at)) < 1e-3));
    parts.joints.forEach((joint) => (joint.color = mix(mix(colors.shape, colors.ink, 0.4), colors.bad, Math.min(1, reddest(joint)))));
    drawArm(view, parts, body, { size: 0.046 });
    view.dot(up(frames[3].slice(0, 3)), 6, colors.s2, { lift: 0.5 });
    drawFrame(view, frames.at(-1), 0.14, { width: 3, lift: 0.6 });
    view.dot(up(frames.at(-1).slice(0, 3)), 7, colors.s3, { lift: 0.8 });
    if (wish.value === "away") view.ball(up(ball), BALL, colors.bad);
    view.flush();

    tracks.forEach(({ dot, text }, i) => {
      dot.style.left = `${50 + (50 * positions[i]) / ranges[i]}%`;
      dot.style.background = tint[i] > 0.6 ? "var(--bad)" : "";
      text.textContent = `${Math.round(positions[i] * DEG)}°`;
    });
    const room = arm.room(...ball, BALL + THICK);
    numbers.set({
      error: most < 1e-4 ? "less than 0.1 mm" : `${digits(1000 * most, 2)} mm`,
      angle: now ? `${Math.round(now.angle * DEG)}°` : "–",
      room: wish.value === "away" ? (room > 0 ? `${Math.round(1000 * room)} mm` : "touches") : "–",
    });
    const stuck = tint.findIndex((t) => t > 0.98);
    if (stuck >= 0) say(`Joint ${stuck + 1} is at its limit and stops. The others make up for it as well as they can.`);
    else say({
      elbow: circle.checked ? "The hand draws its circle, and the elbow still goes where it should." : "The elbow goes around the line from the shoulder to the wrist. Six joints turn, and the hand does not move. Only joint 4 keeps its angle, because the shoulder and the wrist stay equally far apart.",
      away: room > 0 ? `The arm gives way to the ball, and the hand ${circle.checked ? "stays on its circle" : "keeps its place and its direction"}.` : "The ball is too close. The elbow finds no way to make more room for it.",
      middle: "The free motion brings the joints as close to the middle of their ranges as the hand allows. So it can go on longer in every direction.",
      nothing: "The joints only move if the hand needs it, and then as little as possible. Drag the hand.",
    }[wish.value]);
  }

  begin();
  offer();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      step(Math.min(dt, 0.05));
      draw();
      dirty = view.dirty = false;
    },
  };
}
