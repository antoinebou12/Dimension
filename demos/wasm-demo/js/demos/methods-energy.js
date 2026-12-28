// One step as a search for the lowest place of a curve: a ball on a spring has a single unknown.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";

const [MASS, STIFFNESS, START] = [1, 40, 0.1];
/** The heights in the picture, in meters. */
const HIGH = 0.16;
/** Seconds between two steps when it runs, and for the way to the new place. */
const [PAUSE, MOVE] = [1.3, 0.45];

export function mount(root, { BallLab }) {
  const canvas = stage(root, "A ball on a spring, and beside it a curve with the cost of each height");
  const view = new View(canvas, { flat: true });
  legend(root, [["s1", "Cost of the motion"], ["s2", "Energy of the spring"], ["ink", "Both together"], ["bad", "Step with the force of now"]]);
  const bar = controls(root);
  const step = bar.slider("Step of time", { min: 0.02, max: 0.5, step: 0.02, value: 0.2, format: (v) => `${v.toFixed(2)} s` }, () => (view.dirty = true));
  const runs = bar.toggle("Go on by itself", true);
  bar.button("One step", () => (runs.checked = false) || go());
  bar.button("Start again", () => restart());
  const numbers = readouts(root, { now: "Height now", next: "Lowest cost at", jump: "With the force of now", energy: "Energy left" });
  const say = caption(root);
  const first = 0.5 * STIFFNESS * START ** 2;
  let ball, wait, from, moved;

  function restart() {
    ball?.free();
    ball = new BallLab(START, 0, MASS, STIFFNESS);
    [wait, from, moved] = [0, START, MOVE];
    view.dirty = true;
  }

  function go() {
    from = ball.height;
    ball.step(step.value);
    [wait, moved] = [0, 0];
    view.dirty = true;
  }

  /** The best height for the next step, tried out on a copy. */
  function best() {
    const copy = new BallLab(ball.height, ball.velocity, MASS, STIFFNESS);
    copy.step(step.value);
    const { height } = copy;
    copy.free();
    return height;
  }

  /** Where a step goes that only looks at the force of now. */
  function jump() {
    const speed = ball.velocity - (step.value * STIFFNESS * ball.height) / MASS;
    return ball.height + step.value * speed;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const [base, right] = [0.3 * width, width - 14];
    const y = (at) => height / 2 - (at / HIGH) * (height / 2 - 14);
    // The curve is drawn sideways, so that each height is beside the ball at the same height.
    const heights = Array.from({ length: 81 }, (_, i) => HIGH * (i / 40 - 1));
    const costs = heights.map((at) => ball.cost(at, step.value));
    const most = 1.6 * Math.max(first, ...[ball.height, best()].map((at) => ball.cost(at, step.value).reduce((a, b) => a + b)));
    const x = (cost) => base + (cost / most) * (right - base);
    const line = (points, color, wide, dash = []) => {
      c.beginPath();
      points.forEach(([u, v], i) => (i ? c.lineTo(u, v) : c.moveTo(u, v)));
      c.strokeStyle = color;
      c.lineWidth = wide;
      c.setLineDash(dash);
      c.stroke();
      c.setLineDash([]);
    };
    line([[base, 8], [base, height - 8]], colors.line, 1);
    line([[0, y(0)], [right, y(0)]], colors.line, 1, [4, 5]);
    c.save();
    c.beginPath();
    c.rect(base, 0, right - base, height);
    c.clip();
    line(costs.map(([motion], i) => [x(motion), y(heights[i])]), colors.s1, 2);
    line(costs.map(([, spring], i) => [x(spring), y(heights[i])]), colors.s2, 2);
    line(costs.map(([motion, spring], i) => [x(motion + spring), y(heights[i])]), colors.ink, 3);
    c.restore();
    const t = Math.min(1, moved / MOVE);
    const seen = from + (ball.height - from) * t * t * (3 - 2 * t);
    const middle = 0.13 * width;
    // The spring as a zigzag from the bottom, which is at rest at the dashed line.
    const [low, high] = [height - 6, y(seen)];
    line(Array.from({ length: 17 }, (_, i) => [middle + (i === 0 || i === 16 ? 0 : i % 2 ? 9 : -9), low + ((high - low) * i) / 16]), colors.muted, 2);
    const dot = (u, v, radius, color, hollow) => {
      c.beginPath();
      c.arc(u, v, radius, 0, 7);
      c.fillStyle = hollow ? colors.stage : color;
      c.fill();
      c.strokeStyle = color;
      c.lineWidth = 2;
      c.stroke();
    };
    const [next, wrong] = [best(), jump()];
    line([[middle, y(next)], [x(ball.cost(next, step.value).reduce((a, b) => a + b)), y(next)]], fade(colors.ink, 0.5), 1.5, [3, 4]);
    const outside = Math.abs(wrong) > 0.92 * HIGH;
    const shown = y(outside ? 0.92 * HIGH * Math.sign(wrong) : wrong);
    dot(middle, shown, 8, colors.bad, true);
    dot(middle, y(next), 8, colors.ink, true);
    dot(x(ball.cost(next, step.value).reduce((a, b) => a + b)), y(next), 6, colors.ink);
    dot(middle, high, 13, colors.s3);
    c.font = "13px system-ui, sans-serif";
    c.fillStyle = colors["ink-2"];
    c.textAlign = "right";
    c.fillText("Cost →", right, height - 12);
    c.textAlign = "left";
    c.fillText("Spring at rest", 6, y(0) - 6);
    if (outside) {
      c.fillStyle = colors.bad;
      c.fillText(`at ${Math.round(100 * wrong)} cm`, middle + 14, shown + 4);
    }
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (moved < MOVE) {
        moved += dt;
        view.dirty = true;
      }
      wait += dt;
      if (runs.checked && wait > PAUSE) go();
      if (!view.dirty) return;
      view.dirty = false;
      draw();
      const centimeters = (v) => `${(100 * v).toFixed(1)} cm`;
      const energy = 0.5 * STIFFNESS * ball.height ** 2 + 0.5 * MASS * ball.velocity ** 2;
      numbers.set({ now: centimeters(ball.height), next: centimeters(best()), jump: centimeters(jump()), energy: `${((100 * energy) / first).toFixed(0)} %` });
      say(step.value > 0.3
        ? "With such a long step, a jump with the force of now ends farther away than where the ball started, far outside of the picture: that is an explosion. The lowest place of the black curve is always between the ball and the rest of the spring."
        : step.value < 0.08
          ? "With a short step, the blue curve is very steep: moving away from the old path costs much. So both ways agree, and nearly no energy is lost."
          : "Blue: it costs something to leave the path that the ball would take without a force. Orange: it costs something to stretch the spring. The ball goes to the lowest place of the sum.");
    },
  };
}
