// Delta mush step by step on an arm with ribs: blend, smooth, and put the details back.

import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";

const STEPS = [
  "This is the skin at rest. Its ribs are the details that we do not want to lose.",
  "First, linear blending. Here each point listens to one bone only, so nobody had to choose shares. The skin breaks at the elbow.",
  "Now smooth it: each point moves closer to the middle of its neighbors, again and again. The break is gone, but the ribs are gone, too.",
  "At rest, the program looked how far each point was from the smooth skin. It adds this way again, turned with the skin. The ribs are back.",
  "Direct delta mush gives nearly the same skin without any smoothing. All rounds were done once, before the arm moved.",
];
const FINE = STEPS[1].replace("Here each point listens to one bone only, so nobody had to choose shares. The skin breaks at the elbow.", "Each point listens to both bones. The skin does not break, but it gets thin.");
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${v}°`;

export function mount(root, { MushLab }) {
  const view = new View(stage(root, "An arm with ribs, whose skin is repaired in steps. Drag to look from another side.", "tall"), { target: [-0.02, 0.1, 0], fit: [0.3, 0.22], yaw: 0.3, pitch: 0.25 });
  legend(root, [["shape", "Upper arm"], ["s1", "Forearm"]]);
  const steps = player(root, { label: "Step", interval: 2.2, onChange: () => update() });
  const say = caption(root);
  const bar = controls(root);
  const elbow = bar.slider("Bend the elbow", { min: 0, max: 130, step: 5, value: 80, format: degrees }, () => update());
  const twist = bar.slider("Twist the forearm", { min: 0, max: 175, step: 5, value: 40, format: degrees }, () => update());
  const rounds = bar.slider("Rounds of smoothing", { min: 0, max: 120, step: 5, value: 40 }, () => prepare());
  const rough = bar.toggle("One bone for each point", true, () => prepare());
  const numbers = readouts(root, { mush: "Delta mush for one picture", direct: "Direct delta mush", apart: "Largest difference between both" });
  const watches = [new Stopwatch(), new Stopwatch()];

  const solids = new Solids(view);
  let [lab, mesh, tint] = [null, null, null];

  function prepare() {
    lab?.free();
    lab = new MushLab(rounds.value, rough.checked);
    const rest = lab.stage(0);
    if (!mesh) {
      mesh = new ClothSkin(lab.triangles(), rest, { half: 0.0004 });
      tint = Float32Array.from({ length: rest.length / 3 }, (_, i) => (rest[3 * i] > 0 ? 1 : 0));
    }
    steps.setMax(4);
  }

  function update() {
    if (!lab) return;
    lab.setPose(radians(elbow.value), radians(twist.value));
    const repaired = watches[0].run(() => lab.stage(3));
    const direct = watches[1].run(() => lab.stage(4));
    mesh.move(steps.step === 3 ? repaired : steps.step === 4 ? direct : lab.stage(steps.step), tint);
    let apart = 0;
    for (let i = 0; i < direct.length; i += 3) apart = Math.max(apart, Math.hypot(direct[i] - repaired[i], direct[i + 1] - repaired[i + 1], direct[i + 2] - repaired[i + 2]));
    numbers.set({ mush: `${digits(watches[0].value, 2)} ms`, direct: `${digits(watches[1].value, 2)} ms`, apart: `${(1000 * apart).toFixed(1)} mm` });
    say(steps.step === 1 && !rough.checked ? FINE : STEPS[steps.step]);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    solids.draw([{ mesh, color: colors.shape, core: mix(colors.s1, colors.stage, 0.25) }]);
    view.flush();
  }

  prepare();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
