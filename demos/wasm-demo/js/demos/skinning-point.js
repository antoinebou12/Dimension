// One point of the skin that two bones send to two places, and what each way makes out of them.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";

/** The radius of the arm in the picture, and the length of each bone. */
const [RADIUS, BONE] = [0.08, 0.2];
const radians = (degrees) => (degrees * Math.PI) / 180;

export function mount(root, { blendPoint }) {
  const pick = choice(root, "What the forearm does", [["bend", "The elbow bends"], ["twist", "The forearm twists"]], "twist", () => show());
  const canvas = stage(root, "A point near the elbow, the two places where the bones send it, and the two ways to mix them");
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [0.2, 0.11] });
  legend(root, [["s2", "Mean of places"], ["s1", "Mean of movements"]]);
  const bar = controls(root);
  const angle = bar.slider("Angle", { min: 0, max: 175, step: 5, value: 150, format: (v) => `${v}°` }, () => show());
  const share = bar.slider("Share of the forearm", { min: 0, max: 100, step: 5, value: 50, format: (v) => `${v} %` }, () => show());
  const numbers = readouts(root, { linear: "Distance from the bone: mean of places", dual: "Mean of movements" });
  const say = caption(root);

  /** The places as the bones, the linear way and the dual quaternions see them, for the flat view. */
  function places(part) {
    const bend = pick.value === "bend";
    const turn = radians(angle.value);
    const point = bend ? [0, -RADIUS, 0] : [0, RADIUS, 0];
    const all = blendPoint(point, bend ? turn : 0, bend ? 0 : turn, part);
    // A twisted arm is seen from its end.
    return [0, 1, 2, 3].map((i) => (bend ? [all[3 * i], all[3 * i + 1], 0] : [all[3 * i + 2], all[3 * i + 1], 0]));
  }

  function show() {
    const [, , linear, dual] = places(share.value / 100);
    const part = (p) => `${((100 * Math.hypot(p[0], p[1])) / RADIUS).toFixed(0)} %`;
    numbers.set({ linear: part(linear), dual: part(dual) });
    say(pick.value === "bend"
      ? "The picture shows the elbow from the side. The mean of two places is on the straight line between them, so the elbow gets thinner. A mean of two movements is a movement again: it turns the point halfway."
      : "The picture looks along the arm. The straight line between both places passes close to the bone, so the skin falls into it. At 180° nothing is left of the arm.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const bend = pick.value === "bend";
    const circle = Array.from({ length: 73 }, (_, i) => [RADIUS * Math.cos((i * Math.PI) / 36), RADIUS * Math.sin((i * Math.PI) / 36), 0]);
    if (bend) {
      const turn = radians(angle.value);
      view.line([-BONE, 0, 0], [0, 0, 0], colors.shape, 14);
      view.line([0, 0, 0], [BONE * Math.cos(turn), BONE * Math.sin(turn), 0], colors.shape, 14);
    } else {
      view.polygon(circle, { fill: fade(colors.shape, 0.35), lift: -2 });
      view.dot([0, 0, 0], 12, colors.shape);
    }
    view.path(circle, colors.line, 1.5, { dash: [4, 5] });
    const steps = Array.from({ length: 41 }, (_, i) => places(i / 40));
    view.path(steps.map((p) => p[2]), fade(colors.s2, 0.5), 2, { lift: 1 });
    view.path(steps.map((p) => p[3]), fade(colors.s1, 0.5), 2, { lift: 1 });
    const [upper, lower, linear, dual] = places(share.value / 100);
    const label = (p, text) => view.text(p, text, { dx: p[0] > 0.002 ? 12 : -12, dy: p[1] > 0 ? -8 : 18, align: p[0] > 0.002 ? "left" : "right", color: colors["ink-2"] });
    const narrow = view.width < 520;
    view.dot(upper, 5, colors.ink, { lift: 2 });
    label(upper, narrow ? "Upper arm" : "The upper arm sends it here");
    view.dot(lower, 5, colors.ink, { lift: 2 });
    label(lower, narrow ? "Forearm" : "The forearm sends it here");
    view.dot(linear, 8, colors.s2, { lift: 3 });
    view.dot(dual, 8, colors.s1, { lift: 3 });
    view.flush();
  }

  show();
  return {
    redraw: draw,
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
