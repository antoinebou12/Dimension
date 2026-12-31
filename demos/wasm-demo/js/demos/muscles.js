// An arm that only moves because its muscles pull. You drag the place where the hand should go.

import { View, colors, draggable } from "../view.js";
import { barChart } from "../chart.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { places } from "../muscle-arm.js";
import { ArmPicture, follow } from "../arm.js";
import { iconButton } from "../icons.js";

const [BICEPS, BRACHIALIS] = [2, 3];
/** Places of the hand for the exercise, in meters from the shoulder, and seconds for each one. */
const EXERCISE = [[0.3, -0.3], [0.28, 0], [0.3, -0.3], [0.52, -0.08], [0.34, 0.22]];
const PAUSE = 2.2;
/** A blow against the hand in newtons, and how long it takes. */
const BLOW = [0, -120];
const BLOW_TIME = 0.06;

export function mount(root, { MuscleArm, muscleNames }) {
  const { left, right } = split(root);
  const canvas = stage(left, "An arm with bones and six muscles. Drag the ring to move the hand, or drag next to it to look from another side.", "figure");
  const say = caption(left);
  const chart = barChart(right, { title: "How active each muscle is", format: percent });
  const bar = controls(right);
  const weight = bar.slider("Weight in the hand", { min: 0, max: 25, value: 5, format: (v) => `${v} kg` }, () => set());
  const tension = bar.slider("Tense all muscles", { min: 0, max: 50, step: 5, value: 0, format: (v) => `${v} %` }, () => set());
  const skin = bar.slider("Skin", { min: 0, max: 100, step: 5, value: 25, format: (v) => `${v} %` });
  const awake = bar.toggle("The nerves send signals", true, () => set());
  iconButton(bar, "hit", "Hit the hand", () => (blow = BLOW_TIME));
  iconButton(bar, "exercise", "Exercise", () => {
    playing = true;
    clock = 0;
  });
  const numbers = readouts(right, { weight: "Weight in the hand", pull: "Pull of biceps and brachialis", times: "Compared to the weight" });

  const names = muscleNames();
  const arm = new MuscleArm();
  const view = new View(canvas, { target: [0.21, -0.1, 0], fit: [0.47, 0.49], yaw: -0.3, pitch: 0.12 });
  const picture = new ArmPicture(view, arm);
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let clock = 0;
  let blow = 0;
  let goal = [0.3, -0.15];
  /** Seconds for which a muscle gave everything and it was not enough. */
  let failing = 0;

  const set = () => arm.set(weight.value, tension.value / 100, awake.checked);
  set();
  arm.setGoal(...goal);

  draggable(view, () => [{
    at: [...goal, 0],
    reach: 55,
    move: (_, event) => {
      // Where the ray through the pointer meets the plane of the arm.
      const { origin, direction } = view.ray(event);
      if (Math.abs(direction[2]) < 1e-3) return;
      const far = -origin[2] / direction[2];
      const [x, y] = [origin[0] + far * direction[0], origin[1] + far * direction[1]];
      const size = Math.max(1, Math.hypot(x, y) / 0.66);
      goal = [x / size, y / size];
      arm.setGoal(...goal);
      playing = false;
    },
  }]);

  function explain(active, off) {
    if (!awake.checked) return "No signal, no pull. The muscles are slack now, and the arm hangs from the shoulder. It only stops where they are stretched.";
    if (failing > 0.5) return "Too heavy here. At least one muscle gives all that it has, and the weight still goes down. Try a place closer to the body.";
    if (tension.value >= 15) return "All muscles pull at the same time, also against each other. That costs a lot, but a blow moves the hand less.";
    if (off > 0.05) return "The hand is on its way. The muscles need some time to get active, and a muscle that is fast is weak.";
    if (active[5] > 0.04 || active[4] > 0.04) return "Here, the triceps at the back has to help, so that the elbow does not bend too far.";
    return "The arm holds still, but the muscles still work. The ones at the back rest, because gravity already pulls the arm down.";
  }

  function draw(dt = 0) {
    const [elbow, hand] = places(arm.joints());
    follow(view, elbow, hand, weight.value, dt, [goal]);
    const [active, forces] = [arm.activations(), arm.forces()];
    view.clear();
    picture.draw({ load: weight.value, cover: skin.value / 100 });
    const at = view.project([...goal, 0]);
    view.push(1e3, (c) => {
      c.beginPath();
      c.arc(at[0], at[1], 13, 0, 7);
      c.strokeStyle = colors.stage;
      c.lineWidth = 6;
      c.stroke();
      c.strokeStyle = colors.s3;
      c.lineWidth = 3;
      c.stroke();
    });
    if (blow > 0) view.arrow([hand[0], hand[1] + 0.2, 0], [0, -0.16, 0], colors.s2, 4, 1e3);
    view.flush();

    const strongest = Math.max(...active);
    const off = Math.hypot(hand[0] - goal[0], hand[1] - goal[1]);
    chart.update(names.map((name, i) => ({ name, value: active[i], color: "bad" })), { max: 1 });
    const [load, pull] = [9.81 * weight.value, forces[BICEPS] + forces[BRACHIALIS]];
    numbers.set({ weight: `${Math.round(load)} N`, pull: `${Math.round(pull)} N`, times: load ? `${(pull / load).toFixed(1)} times` : "–" });
    say(explain(active, off));
    return { strongest, off };
  }

  let last = draw();
  return {
    redraw: () => (last = draw()),
    frame(dt) {
      if (playing) {
        clock += dt;
        goal = EXERCISE[Math.floor(clock / PAUSE) % EXERCISE.length];
        arm.setGoal(...goal);
      }
      arm.push(...(blow > 0 ? BLOW : [0, 0]));
      blow -= dt;
      arm.advance(dt);
      failing = last.strongest > 0.99 && last.off > 0.04 ? failing + dt : Math.max(0, Math.min(failing, 1) - dt);
      last = draw(dt);
    },
  };
}
