// Thousands of balls and boxes that a compute shader moves on the graphics card.

import { View, colors } from "../view.js";
import { add } from "../math.js";
import { iconButton } from "../icons.js";
import { caption, choice, controls, digits, millimeters, readouts, stage } from "../ui.js";
import { Bodies } from "../gpu/bodies.js";
import { Clockwork, speedText } from "../gpu/clockwork.js";
import { NEED, openCard } from "../gpu/device.js";
import { Runner } from "../gpu/runner.js";
import { Scene } from "../gpu/scene.js";

const WORDS = {
  rain: "Balls and boxes rain into a basin. Tap the picture to throw a heavy ball at that place.",
  pyramid: "Every box rests on up to four others. Throw a ball, and watch the hole fill up again.",
  towers: "Hollow towers of bricks, without mortar. Only friction and weight hold them.",
  drum: "Four blades lift the pile until it slides. Each picture has thousands of new contacts.",
};

const triples = (flat) => Array.from({ length: flat.length / 3 }, (_, i) => ({ ball: Boolean(flat[3 * i]), first: flat[3 * i + 1], count: flat[3 * i + 2] }));

export function mount(root, { GpuBodies }) {
  const pick = choice(root, "Scene", [["rain", "Rain"], ["pyramid", "Pyramid"], ["towers", "Towers"], ["drum", "Drum"]], "rain", () => start());
  const canvas = stage(root, "Thousands of balls and boxes that fall, stack and roll", "tall grab");
  const say = caption(root);
  const numbers = readouts(root, { bodies: "Bodies", contacts: "Contacts", colors: "Colors", time: "One step on the card", overlap: "Deepest overlap", speed: "Mean speed", lost: "Lost", clock: "Simulated time" });
  const bar = controls(root);
  const clock = new Clockwork(bar, () => start());
  iconButton(bar, "throw", "Throw a ball", () => toss());
  const count = bar.select("Bodies", [["2000", "2,000"], ["5000", "5,000"], ["10000", "10,000"], ["20000", "20,000"], ["40000", "40,000"]], "10000", () => start());
  const substeps = bar.slider("Substeps", { min: 2, max: 12, value: 6 }, (value) => world?.lab.setSubsteps(value));
  bar.toggle("Show the speed", false, (on) => {
    if (!skin) return;
    skin.speed = on;
    skin.paint();
  });
  const view = new View(canvas, { target: [0, 3, 0], fit: [8, 5] });
  let [card, world, scene, skin] = [];
  let still = null;
  let wait = 0;
  let asked = 0;

  async function build() {
    const turn = ++asked;
    card ??= await openCard();
    if (turn !== asked) return;
    if (!card) return withoutCard();
    say("The card is getting ready …");
    const made = await Runner.create(card, new GpuBodies(pick.value, Number(count.value), substeps.value));
    if (turn !== asked) return made.destroy();
    const { lab, buffers } = made;
    world?.destroy();
    scene?.destroy();
    skin?.destroy();
    world = made;
    const { reach, edge } = look(lab);
    scene = new Scene(card, view, { reach });
    const speed = skin?.speed;
    const [bodies, shapes] = Array.from(lab.results(), (i) => buffers[i]);
    skin = new Bodies(scene, { bodies, shapes, kinds: lab.kinds(), parts: triples(lab.parts()), edge });
    skin.speed = speed;
    skin.paint();
    scene.things = [skin];
    clock.reset(lab.pace);
    say(WORDS[pick.value]);
    root.dataset.card = card.name;
  }

  function look(lab) {
    const [x, y, z, width, height, yaw, pitch, reach, edge] = lab.view();
    Object.assign(view, { target: [x, y, z], fit: [width, height], yaw, pitch });
    view.resize();
    return { reach, edge };
  }

  function withoutCard() {
    root.dataset.card = "none";
    for (const part of root.querySelectorAll(".example-selector, .readouts, .controls")) part.hidden = true;
    say(NEED);
    still = new GpuBodies("pyramid", 200, 1);
    look(still);
    view.dirty = true;
  }

  /** A quiet picture for browsers without a card. */
  function drawStill() {
    const palette = [colors.shape, colors.s1, colors.s2, colors.s3, colors.s1, colors.s2, colors.s2, colors.shape];
    const kinds = still.kinds().slice(-still.count);
    const boxes = still.boxes();
    view.clear();
    view.floor(6);
    kinds.forEach((kind, i) => {
      const at = (from, to) => [...boxes.subarray(10 * i + from, 10 * i + to)];
      view.box(at(0, 3), at(3, 6), at(6, 10), palette[kind]);
    });
    view.flush();
  }

  /** Throws a ball along a line of sight, or at the middle of the scene. */
  function toss(sight) {
    if (!world) return;
    const { origin, direction } = sight ?? { origin: add(view.target, view.fromView([0, 0, view.far])), direction: view.fromView([0, 0, -view.far]) };
    world.lab.throw(origin, direction, view.far);
  }

  let press = null;
  canvas.addEventListener("pointerdown", (e) => (press = [e.clientX, e.clientY]));
  canvas.addEventListener("pointerup", (e) => {
    if (press && Math.hypot(e.clientX - press[0], e.clientY - press[1]) < 5) toss(view.ray(e));
    press = null;
  });

  /** The next steps need to know how many colors the card used, and `all` also asks for the bodies. */
  function ask(now, all) {
    const { lab } = now;
    const [bodies, , found] = lab.results();
    const { steps, count, pace } = lab;
    return now.read(all ? [found, bodies] : [found], (words, state) => ({
      learned: lab.learn(new Uint32Array(words), steps), motion: state && lab.motion(new Float32Array(state)), count, seconds: steps * pace,
    }));
  }

  function step(timed) {
    const now = world;
    now.step(timed);
    if (now.asking) return;
    now.asking = true;
    ask(now, false).catch(() => {}).finally(() => (now.asking = false));
  }

  async function measure() {
    const now = world;
    if (now.measuring) return;
    now.measuring = true;
    const answer = await ask(now, true).finally(() => (now.measuring = false));
    if (!answer) return;
    const [contacts, used, waiting, depth] = answer.learned;
    const [speed, lost] = answer.motion;
    numbers.set({
      bodies: answer.count.toLocaleString("en-US"), contacts: contacts.toLocaleString("en-US"),
      colors: waiting ? `${used}, ${waiting} wait` : used,
      time: card.clock?.value ? `${digits(card.clock.value, 2)} ms` : "not measured",
      overlap: millimeters(depth), speed: speedText(speed), lost, clock: `${answer.seconds.toFixed(0)} s`,
    });
  }

  const start = () => build().catch((error) => {
    console.error(error);
    say(`The graphics card could not start: ${error.message}`);
  });
  start();
  return {
    redraw() {
      skin?.paint();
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
      const steps = clock.tick(card, dt, step);
      if (steps === null || !(steps || view.dirty)) return;
      scene.draw();
      view.dirty = false;
      wait -= dt;
      if (wait > 0) return;
      wait = 0.4;
      measure();
    },
  };
}
