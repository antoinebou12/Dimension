// A chain of places with measured motions between them, before and after the loop is closed.

import { View, colors, mix } from "../view.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { robot } from "./slam-drive.js";

const MOST = 6;

export function mount(root, { SlamLoop }) {
  const loop = choice(root, "Last link", [["open", "Loose end"], ["closed", "Closed loop"]], "closed", () => compute());
  const canvas = stage(root, "Places on a round way, linked like a chain. The true way is dashed");
  legend(root, [["ink", "The true way"], ["s1", "Link without tension"], ["bad", "Link with tension"], ["good", "Link that closes the loop"]]);
  const say = caption(root);
  const rounds = player(root, { label: "Round", onChange: () => (view.dirty = true), interval: 0.9 });
  const bar = controls(root);
  const turn = bar.slider("Error of each angle", { min: -4, max: 4, step: 0.5, value: 2.5, format: (v) => `${v}°` }, () => compute());
  const noise = bar.slider("Random errors", { min: 0, max: 100, step: 5, value: 30, format: (v) => `${v}%` }, () => compute());
  const trust = bar.slider("Trust in the last link", { min: -3, max: 3, step: 0.5, value: 1, format: (v) => `${digits(10 ** v, 2)} ×` }, () => compute());
  const numbers = readouts(root, { error: "Mean error of the places", tension: "Tension of all links" });

  const view = new View(canvas, { flat: true, fit: [6.4, 4.2] });
  let truth = [];
  let steps = [];

  function compute() {
    const graph = new SlamLoop(turn.value, noise.value / 100, 5);
    if (loop.value === "closed") graph.close(10 ** trust.value);
    truth = groups(graph.truth(), 3);
    const now = () => ({ poses: groups(graph.poses(), 3), links: groups(graph.links(), 5), error: graph.error(), tension: graph.tension() });
    steps = [now()];
    for (let i = 0; i < MOST && loop.value === "closed"; i++) {
      graph.round();
      steps.push(now());
    }
    graph.free();
    rounds.setMax(steps.length - 1);
    view.dirty = true;
  }

  function redraw() {
    view.clear();
    const { poses, links, error, tension } = steps[Math.min(rounds.step, steps.length - 1)];
    strokePath(view, [...truth, truth[0]], colors.muted, 1.5, { dash: [5, 5] });
    links.forEach((link, i) => {
      const closes = loop.value === "closed" && i === links.length - 1;
      strokePieces(view, [link], closes ? colors.good : mix(colors.s1, colors.bad, Math.min(1, link[4] / 1.5)), closes ? 4 : 3, { lift: 1 });
    });
    poses.forEach((pose, i) => robot(view, pose, i ? colors.s1 : colors.ink, { size: 0.16 }));
    view.text([poses[0][0], poses[0][1], 0], "start", { dy: 22, align: "center" });
    view.flush();
    numbers.set({ error: `${digits(100 * error, 2)} cm`, tension: tension < 1e-9 ? "0" : digits(tension, 3) });
    say(loop.value === "open" ? "Every link is as long as measured, so nothing has tension. The robot cannot know that it is wrong."
      : rounds.step === 0 ? "The robot recognized the start. The green link says that both ends belong together, and it is stretched far."
      : rounds.step < steps.length - 1 ? "One round of Gauss and Newton. Every place moved to where the springs around it want it."
      : "The springs are at rest. No link is far from its measurement, and the way is almost the true one.");
  }

  compute();
  return {
    frame(dt) {
      rounds.tick(dt);
      if (!view.dirty) return;
      redraw();
      view.dirty = false;
    },
    redraw,
  };
}
