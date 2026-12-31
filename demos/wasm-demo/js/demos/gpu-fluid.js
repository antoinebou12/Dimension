// A tank of water with up to 400,000 particles that a compute shader moves on the graphics card.

import { View, colors, mix } from "../view.js";
import { iconButton } from "../icons.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { Clockwork, speedText } from "../gpu/clockwork.js";
import { NEED, openCard } from "../gpu/device.js";
import { Props } from "../gpu/props.js";
import { Runner } from "../gpu/runner.js";
import { Scene } from "../gpu/scene.js";
import { Water } from "../gpu/water.js";

const WORDS = {
  dam: "A block of water falls over, runs through the tank and comes back. Drag the slider to move the tank.",
  pillar: "The wave has to go around a pillar. Behind it, both halves meet again.",
  waves: "The left wall goes back and forth. Every push sends a wave through the tank.",
  splash: "A cube of water falls into a pool.",
};

export function mount(root, { GpuWater }) {
  const pick = choice(root, "Scene", [["dam", "Dam"], ["pillar", "Pillar"], ["waves", "Waves"], ["splash", "Splash"]], "dam", () => start());
  const canvas = stage(root, "Water in a glass tank, made of many particles", "tall grab");
  const say = caption(root);
  const numbers = readouts(root, { drops: "Particles", nodes: "Nodes of the grid", time: "One step on the card", substeps: "Substeps", density: "Density", speed: "Mean speed", height: "Mean height", lost: "Lost", clock: "Simulated time" });
  const bar = controls(root);
  const clock = new Clockwork(bar, () => start());
  iconButton(bar, "shake", "Shake the tank", () => world?.lab.shake());
  const count = bar.select("Particles", [["50000", "50,000"], ["100000", "100,000"], ["200000", "200,000"], ["400000", "400,000"]], "100000", () => start());
  const looks = bar.select("Show", [["water", "Water"], ["balls", "Balls, by speed"]], "water", () => paint());
  const move = bar.slider("Move the tank", { min: -3, max: 3, step: 0.1, value: 0, format: (v) => `${v} m` });
  const view = new View(canvas, { target: [0, 2, 0], fit: [8, 5], yaw: 0.45, pitch: 0.3 });
  let [card, world, scene, water, frameOf, still] = [];
  let wait = 0;
  let asked = 0;

  async function build() {
    const turn = ++asked;
    card ??= await openCard();
    if (turn !== asked) return;
    if (!card) return withoutCard();
    say("The card is getting ready …");
    const made = await Runner.create(card, new GpuWater(pick.value, Number(count.value)));
    if (turn !== asked) return made.destroy();
    for (const old of [world, scene, water, frameOf]) old?.destroy();
    world = made;
    const { lab, buffers } = made;
    move.value = 0;
    clock.reset(lab.pace);
    const [long] = look(lab);
    scene = new Scene(card, view, { reach: 0.75 * long + 2, floor: 2.4 * long });
    const { cell, full, corner } = lab;
    const drops = Array.from(lab.drops(), (i) => buffers[i]);
    water = new Water(scene, { drops, turn: 0, count: lab.count, cell, full, corner }, 0.62 * cell);
    frameOf = new Props(scene);
    scene.things = [frameOf, water];
    paint();
    say(WORDS[pick.value]);
    root.dataset.card = card.name;
  }

  function look(lab) {
    const [x, y, z] = lab.size();
    Object.assign(view, { target: [0, 0.42 * y, 0], fit: [0.68 * x, 0.8 * y] });
    view.resize();
    return [x, y, z];
  }

  function withoutCard() {
    root.dataset.card = "none";
    for (const part of root.querySelectorAll(".example-selector, .readouts, .controls")) part.hidden = true;
    say(NEED);
    still = new GpuWater("dam", 100);
    look(still);
  }

  /** A quiet picture for browsers without a card. */
  function drawStill() {
    const [x, y, z] = still.size();
    const [, , , w, h] = still.block();
    view.clear();
    view.floor(10, 2);
    view.box([(w - x) / 2, h / 2, 0], [w / 2, h / 2, z / 2], [1, 0, 0, 0], colors.s1);
    view.wireBox([-x / 2, 0, -z / 2], [x / 2, y, z / 2], colors.muted, 1.5);
    view.flush();
  }

  function paint() {
    if (!water) return;
    water.balls = looks.value === "balls";
    water.paint();
    view.dirty = true;
  }

  /** The bars of the tank, its pillar and the wall that moves. */
  function furnish() {
    const { lab } = world;
    const { cart, wall } = lab;
    const pillar = lab.pillar();
    const [x, y, z] = lab.size().map((v) => v / 2);
    const thin = 0.05;
    const gray = colors.shape;
    const list = [];
    for (const a of [-1, 1]) {
      for (const b of [-1, 1]) {
        list.push({ place: [cart + a * (x + thin), y, b * (z + thin)], half: [thin, y, thin], color: gray });
        list.push({ place: [cart, a > 0 ? 2 * y : thin, b * (z + thin)], half: [x + 2 * thin, thin, thin], color: gray });
        list.push({ place: [cart + a * (x + thin), b > 0 ? 2 * y : thin, 0], half: [thin, thin, z], color: gray });
      }
    }
    if (pillar) {
      const [px, pz, radius] = pillar;
      list.push({ place: [cart + px - x, y, pz - z], half: [radius, y, radius], color: mix(gray, colors.s2, 0.6), round: true });
    }
    if (wall !== undefined) list.push({ place: [cart - x + wall - 0.08, 0.7 * y, 0], half: [0.08, 0.7 * y, z], color: colors.s2 });
    frameOf.set(list);
    water.shift = [cart - x, 0, -z];
    water.world.turn = water.world.drops.indexOf(world.buffers[lab.drops()[0]]);
    water.paint();
  }

  async function measure() {
    const now = world;
    if (now.measuring) return;
    now.measuring = true;
    const { lab } = now;
    const { steps, pace, count: all, nodes, substeps } = lab;
    const answer = await now.read([lab.drops()[0]], (drops) => lab.measure(new Float32Array(drops))).finally(() => (now.measuring = false));
    if (!answer) return;
    const [speed, density, height, lost] = answer;
    numbers.set({
      drops: all.toLocaleString("en-US"), nodes: nodes.toLocaleString("en-US"), substeps,
      time: card.clock?.value ? `${digits(card.clock.value, 2)} ms` : "not measured", density: `${(100 * density).toFixed(1)} %`,
      speed: speedText(speed), height: `${height.toFixed(2)} m`, lost, clock: `${(steps * pace).toFixed(0)} s`,
    });
  }

  const start = () => build().catch((error) => {
    console.error(error);
    say(`The graphics card could not start: ${error.message}`);
  });
  start();
  return {
    redraw() {
      paint();
      view.dirty = true;
    },
    frame(dt) {
      if (root.dataset.card === "none") {
        if (view.dirty) drawStill();
        view.dirty = false;
        return;
      }
      if (!world) return;
      if (card.lost) throw new Error(card.lost);
      const steps = clock.tick(card, dt, (timed) => world.step(timed, move.value));
      if (steps === null || !(steps || view.dirty)) return;
      furnish();
      scene.draw();
      view.dirty = false;
      wait -= dt;
      if (wait > 0) return;
      wait = 0.5;
      measure();
    },
  };
}
