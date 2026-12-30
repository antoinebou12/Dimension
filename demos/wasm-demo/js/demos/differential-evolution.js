// One trial after the other: two members give a step, a third one takes it, and a fourth one is tested.

import { colors, fade } from "../view.js";
import { Ground } from "../ground.js";
import { groups } from "../fields.js";
import { TERRAINS, TerrainMap, terrainOptions } from "../terrains.js";
import { caption, choice, controls, digits, h, legend, player, readouts } from "../ui.js";

const MEMBERS = 14;
const TRIALS = 60;
const PHASES = 5;

export function mount(root, wasm) {
  const { EvolutionGroup } = wasm;
  const terrain = choice(root, "Terrain", terrainOptions("canyon", "banana", "eggs", "decoy", "bowl"), "banana", () => load());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new Ground(left, "A terrain with the members of the group, and how a new place is made", { className: "square", tall: 0.5 });
  const map = new TerrainMap(view, wasm);
  legend(right, [["ink", "Members"], ["s2", "The member that is tested"], ["s1", "The step, and the new place"], ["s3", "Lowest point"]]);
  const say = caption(right);
  const steps = player(right, { label: "Step", interval: 1.4, onChange: () => (view.dirty = true) });
  const row = controls(right);
  const reach = row.slider("Length of the step F", { min: 0.1, max: 1.5, step: 0.1, value: 0.7 }, () => load());
  const mixing = row.slider("Chance to take a new number CR", { min: 0, max: 1, step: 0.1, value: 0.5, format: (v) => `${Math.round(100 * v)}%` }, () => load());
  row.button("Next member", () => steps.go((Math.floor(steps.step / PHASES) + 1) * PHASES));
  row.button("Other group", () => {
    seed += 1;
    load();
  });
  const out = readouts(right, { member: "Member", old: "Its height", trial: "Height of the new place", best: "Lowest so far" });

  let seed = 2;
  let trials = [];

  function load() {
    map.show(terrain.value);
    const group = new EvolutionGroup(terrain.value, MEMBERS, seed);
    trials = Array.from({ length: TRIALS }, () => {
      const [places, heights, best] = [groups(group.places(), 2), Array.from(group.heights()), group.height];
      const [target, base, ahead, behind, mx, my, x, y, height, won] = group.step(reach.value, mixing.value);
      return { places, heights, best, target, base, ahead, behind, mutant: [mx, my], place: [x, y], height, won: won === 1 };
    });
    group.free();
    steps.restart();
    steps.setMax(TRIALS * PHASES - 1);
  }

  function draw() {
    const trial = trials[Math.floor(steps.step / PHASES)];
    const phase = steps.step % PHASES;
    const at = (member) => [...trial.places[member], 0];
    const minus = (a, b) => [a[0] - b[0], a[1] - b[1], 0];
    view.clear();
    map.draw();
    const chosen = [trial.base, trial.ahead, trial.behind];
    trial.places.forEach((_, member) => {
      if (member === trial.target) return;
      const busy = phase > 0 && chosen.includes(member);
      view.dot(at(member), busy ? 6.5 : 4.5, phase > 0 && !busy ? fade(colors.ink, 0.5) : colors.ink, { lift: 3 });
    });
    const accepted = phase === 4 && trial.won;
    view.dot(at(trial.target), 7, accepted ? fade(colors.s2, 0.35) : colors.s2, { lift: 4 });
    const tag = (place, text, color) => {
      // Names stay inside of the picture.
      const [x] = view.project(place);
      const right = x > view.width - 90;
      view.text(place, text, { color, dx: right ? -10 : 10, align: right ? "right" : "left" });
    };
    const mutant = [...trial.mutant, 0];
    const place = [...trial.place, 0];
    if (phase === 1 || phase === 2) {
      const step = minus(at(trial.ahead), at(trial.behind));
      view.arrow(at(trial.behind), step, phase === 1 ? colors.s1 : fade(colors.s1, 0.4), 2.5, 5);
      tag(at(trial.behind), "b", colors.ink);
      tag(at(trial.ahead), "a", colors.ink);
    }
    if (phase >= 1 && phase < 4) tag(at(trial.base), "start", colors.ink);
    if (phase === 2 || phase === 3) view.arrow(at(trial.base), minus(mutant, at(trial.base)), phase === 2 ? colors.s1 : fade(colors.s1, 0.35), 2.5, 5);
    if (phase === 3) {
      // The new place is one of the corners between the tested member and the end of the step.
      const [a, b] = [at(trial.target), mutant];
      view.path([[a[0], a[1], 0], [b[0], a[1], 0], [b[0], b[1], 0], [a[0], b[1], 0], [a[0], a[1], 0]], fade(colors.ink, 0.45), 1.2, { dash: [4, 4], lift: 5 });
    }
    if (phase >= 3) {
      view.dot(place, 7, phase === 4 && !trial.won ? fade(colors.s1, 0.35) : colors.s1, { lift: 6 });
      if (phase === 3) tag(place, "new place", colors.s1);
    }
    if (accepted) view.arrow(at(trial.target), minus(place, at(trial.target)), colors.s2, 1.5, 5);
    view.flush();

    const old = trial.heights[trial.target];
    out.set({
      member: `${trial.target + 1} of ${MEMBERS}`, old: digits(old),
      trial: phase >= 3 ? digits(trial.height) : "–",
      best: digits(phase === 4 ? Math.min(trial.best, trial.won ? trial.height : Infinity) : trial.best),
    });
    say(sentence(trial, phase));
  }

  function sentence(trial, phase) {
    const moved = [0, 1].map((axis) => trial.place[axis] === trial.mutant[axis]);
    return [
      `It is the turn of the orange member. Can the group find a better place for it? The terrain is ${TERRAINS[terrain.value].about}.`,
      "Three other members are drawn by chance. The way from b to a gives a direction and a length.",
      `A part of this step, ${digits(reach.value, 2)} times its length, is added to the third member.`,
      moved[0] && moved[1] ? "The new place takes both numbers from the end of the step."
        : `The new place takes only the ${moved[0] ? "horizontal" : "vertical"} number from the end of the step, and the other one from the orange member.`,
      trial.won ? "The new place is lower, so the orange member moves there." : "The new place is higher, so nothing changes. Then the next member has its turn.",
    ][phase];
  }

  load();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
