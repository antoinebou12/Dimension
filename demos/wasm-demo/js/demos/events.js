// Things that roll through two gates, and everything that the simulation tells about it.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { WorldScene, clock } from "../world-scene.js";
import { pullable } from "../joint-scene.js";
import { axisAngle } from "../math.js";

const DT = 1 / 60;
const SECONDS = 8;
const COUNT = 12;
const ROWS = [["touched", "Touch"], ["hits", "Hit"], ["entered", "Enter"], ["left", "Leave"], ["slept", "Sleep"], ["woke", "Wake"]];
const COLORS = { touched: "muted", hits: "s2", entered: "s3", left: "s3", slept: "s1", woke: "s1" };

export function mount(root, { WorldLab }) {
  const canvas = stage(root, "Balls and boxes that slide down a chute, through a gate, and pile up in a bin. Pull them with the pointer.", "tall");
  const strip = stage(root, "The events of the last eight seconds, one row for each kind.", "low");
  legend(root, [["s2", "Hit, larger if faster"], ["s3", "Sensor"], ["s1", "Sleep"], ["muted", "Touch"]]);
  const say = caption(root);
  const numbers = readouts(root, { passed: "Through the gate", inside: "In the bin", moved: "Moved in this step", loudest: "Fastest hit" });
  const bar = controls(root);
  const sound = bar.toggle("Sound", false, () => sound.checked && (speaker ??= new AudioContext()).resume());
  const view = new View(canvas, { target: [0.2, 0.95, 0], fit: [2.9, 1.45], yaw: 0.35, pitch: 0.3 });
  const time = new View(strip, { flat: true, target: [0, 0, 0], fit: [1, 1] });
  const scene = new WorldScene(view, { low: [-3.4, 0, -3.4], high: [3.4, 3, 3.4], tiles: 2, soft: 0.2 }).load(new WorldLab());
  const due = clock(DT);
  let speaker = null;
  const log = [];
  let now = 0;
  let passed = 0;
  let inside = 0;
  let loudest = 0;
  let next = 0;
  let wait = 0;
  let glow = 0;
  let dirty = true;
  say("The simulation keeps a list of what happened in each step. A game reads it to play sounds, count goals or open doors, and it only draws anew what has moved.");

  scene.floor();
  const slope = axisAngle([0, 0, 1], -0.42);
  scene.add("box", [1.25, 0.05, 0.42], [-1.35, 1.35, 0], { turn: slope, friction: 0.15 });
  for (const z of [-0.45, 0.45]) scene.add("box", [1.25, 0.16, 0.03], [-1.35, 1.45, z], { turn: slope, friction: 0.05 });
  const bin = [[1.35, 0.03, 0, 0.85, 0.03, 0.6], [2.22, 0.35, 0, 0.03, 0.35, 0.6], [1.35, 0.28, -0.62, 0.85, 0.28, 0.03], [1.35, 0.13, 0.62, 0.85, 0.13, 0.03], [0.48, 0.2, 0, 0.03, 0.2, 0.6]];
  for (const [x, y, z, ...half] of bin) scene.add("box", half, [x, y, z], { friction: 0.6 });
  const sensor = (at, half) => {
    const body = scene.add("box", half, at, { color: "s3", cover: 0.16 });
    scene.lab.makeSensor(body);
    return body;
  };
  const gate = sensor([-0.12, 0.98, 0], [0.05, 0.45, 0.45]);
  const well = sensor([1.35, 0.4, 0], [0.82, 0.33, 0.58]);
  const things = Array.from({ length: COUNT }, (_, i) => {
    const at = [-9 - i, 0.5, 9];
    return i % 3 === 1 ? scene.add("box", [0.13, 0.13, 0.13], at, { mass: 2, color: "seq-1", friction: 0.2 })
      : scene.add("ball", [0.12 + 0.02 * (i % 2)], at, { mass: 2, color: "s1", friction: 0.4, bounce: 0.3 });
  });
  pullable(view, () => scene, 150);

  /** A short knock. The faster the hit, the louder. */
  function knock(speed) {
    if (!sound.checked || !speaker) return;
    const [voice, volume] = [speaker.createOscillator(), speaker.createGain()];
    const start = speaker.currentTime;
    voice.frequency.setValueAtTime(260 + 60 * Math.min(speed, 6), start);
    voice.frequency.exponentialRampToValueAtTime(90, start + 0.08);
    volume.gain.setValueAtTime(Math.min(0.3, 0.05 * speed), start);
    volume.gain.exponentialRampToValueAtTime(1e-3, start + 0.12);
    voice.connect(volume).connect(speaker.destination);
    voice.start(start);
    voice.stop(start + 0.13);
  }

  function step() {
    const { lab } = scene;
    wait -= DT;
    if (wait < 0) {
      const thing = things[next++ % COUNT];
      lab.place(thing, [-2.3, 2.35, 0.12 * Math.sin(5 * next)], axisAngle([0.3, 1, 0.2], next));
      wait = 0.9;
    }
    lab.step(DT);
    now += DT;
    glow = Math.max(0, glow - 2 * DT);
    const hits = lab.hits();
    for (let i = 0; i < hits.length; i += 7) {
      const speed = hits[i + 5];
      log.push({ kind: "hits", time: now, size: speed });
      loudest = Math.max(0.995 * loudest, speed);
      knock(speed);
    }
    for (const [kind] of ROWS) {
      if (kind === "hits") continue;
      const list = lab.events(kind);
      const wide = kind === "slept" || kind === "woke" ? 1 : 2;
      for (let i = 0; i < list.length; i += wide) {
        log.push({ kind, time: now, size: 1 });
        const by = kind === "entered" ? 1 : -1;
        if (wide === 2 && list[i] === gate && by === 1 && kind === "entered") {
          passed++;
          glow = 1;
        }
        if (list[i] === well && (kind === "entered" || kind === "left")) inside += by;
      }
    }
    while (log.length && log[0].time < now - SECONDS) log.shift();
    loudest *= 0.998;
    dirty = true;
  }

  function drawStrip() {
    time.clear();
    const [w, tall] = [time.width / 2 / time.scale, time.height / 2 / time.scale];
    const start = -w + 0.09 * Math.max(1, 640 / time.width) * w * 2;
    const x = (t) => start + ((t - now + SECONDS) / SECONDS) * (0.97 * w - start);
    ROWS.forEach(([kind, name], row) => {
      const y = tall * (0.84 - (1.68 * row) / (ROWS.length - 1));
      time.line([start, y, 0], [0.97 * w, y, 0], fade(colors.muted, 0.35), 1);
      time.text([-0.985 * w, y, 0], name, { dx: 0, dy: 4 });
      for (const item of log) {
        if (item.kind !== kind) continue;
        const radius = kind === "hits" ? Math.min(11, 2 + 1.5 * item.size) : 4;
        time.dot([x(item.time), y, 0], radius, kind === "touched" ? fade(colors.muted, 0.7) : colors[COLORS[kind]], { ring: false, lift: 1 });
      }
    });
    time.flush();
  }

  function draw() {
    const asleep = scene.lab.sleeping();
    view.clear();
    scene.render({
      colorOf: (i) => (i === gate ? mix(colors.s3, "#ffffff", 0.6 * glow) : things.includes(i) && asleep[i] ? mix(colors[scene.bodies[i].color], colors.shape, 0.75) : undefined),
    });
    view.flush();
    drawStrip();
    numbers.set({ passed: String(passed), inside: String(inside), moved: `${scene.lab.events("moved").length} of ${COUNT}`, loudest: `${loudest.toFixed(1)} m/s` });
  }

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      if (dirty || view.dirty || time.dirty) draw();
      dirty = view.dirty = time.dirty = false;
    },
  };
}
