// The random paths behind one pixel, in a side view of the room, one step at a time.

import { View, colors, draggable, fade } from "../view.js";
import { barChart } from "../chart.js";
import { caption, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { vectors } from "../math.js";

const SIDE = 200;
const PASSES = 60;
const COUNT = 8;
const [LAMP, ASKED, MISS] = [3, 4, 5];
const PLACES = ["a rough surface, and a random direction takes it on", "the mirror, which gives it exactly one direction", "glass, where chance decides between through and back"];
const hex = (rgb) => `#${rgb.map((v) => Math.round(255 * Math.sqrt(v)).toString(16).padStart(2, "0")).join("")}`;

export function mount(root, { PathTracer }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  left.append(h("h3", {}, "Pick a pixel"));
  const picture = new View(stage(left, "The room, with a cross at the chosen pixel"), { flat: true });
  right.append(h("h3", {}, "Its paths, from the side (drag to turn)"));
  const room = new View(stage(right, "Side view of the room with the paths of light. Drag to turn it."), {
    target: [0, 0.98, 0.2], fit: [1.95, 1.3], yaw: 1.2, pitch: 0.16,
  });
  legend(root, [["s2", "Brings light to the pixel"], ["muted", "Brings no light"], ["s1", "Question to the lamp"]]);
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => (dirty = true) });
  const say = caption(root);
  const lower = h("div", { class: "pair" });
  root.append(lower);
  const [bars, side] = [h("div"), h("div")];
  lower.append(bars, side);
  const chart = barChart(bars, { title: "Light from each path", format: (v) => digits(v, 2), onSelect: pick });
  const numbers = readouts(side, { mean: "Average of these paths", dark: "Paths without light", exact: "The pixel after 60 paths" });
  const bar = controls(side);
  const across = bar.slider("Pixel from the left", { min: 0, max: SIDE - 1, value: 46 }, () => choose());
  const down = bar.slider("Pixel from the top", { min: 0, max: SIDE - 1, value: 176 }, () => choose());
  bar.button(`Next ${COUNT} paths`, () => ((skip += COUNT), choose(false)));

  const tracer = new PathTracer(SIDE, 1000, true, true);
  const walls = vectors(tracer.walls());
  const balls = tracer.balls();
  const image = new Pixels(SIDE, SIDE);
  let frame = { x: 0, y: 0, scale: 1 };
  let paths = [];
  let chosen = 0;
  let skip = 0;
  let dirty = true;

  function choose(fromStart = true) {
    if (fromStart) skip = 0;
    paths = read(tracer.pathsOf(across.value, down.value, skip, COUNT));
    numbers.set({ exact: digits(average(read(tracer.pathsOf(across.value, down.value, 0, PASSES))), 2) });
    // Start with a path that shows something: the longest one that brings light.
    const score = (p) => (p.light > 0 ? 100 : 0) + Math.min(p.steps.length, 9);
    pick(paths.reduce((best, p, i) => (score(p) > score(paths[best]) ? i : best), 0));
  }

  function read(flat) {
    const out = [];
    for (let i = 0; i < flat.length;) {
      const [r, g, b, count] = flat.slice(i, i + 4);
      const own = Array.from({ length: count }, (_, k) => {
        const s = flat.subarray(i + 4 + 8 * k, i + 12 + 8 * k);
        return { kind: s[0], from: [s[1], s[2], s[3]], to: [s[4], s[5], s[6]], light: s[7] };
      });
      out.push({ light: 0.2126 * r + 0.7152 * g + 0.0722 * b, steps: own });
      i += 4 + 8 * count;
    }
    return out;
  }

  function pick(i) {
    chosen = i;
    chart.update(paths.map((p, k) => ({
      name: `Path ${skip + k + 1}`, value: p.light, color: "s2", active: k === chosen,
    })));
    numbers.set({
      mean: digits(average(paths), 2),
      dark: `${paths.filter((p) => p.light === 0).length} of ${paths.length}`,
    });
    const count = paths[i].steps.length;
    steps.setMax(count, count);
    dirty = true;
  }

  draggable(picture, () => [{
    at: [0, 0, 0],
    reach: 1e4,
    move(_, event) {
      const box = picture.canvas.getBoundingClientRect();
      const place = (v) => Math.max(0, Math.min(SIDE - 1, Math.floor(v / frame.scale)));
      across.value = place(event.clientX - box.left - frame.x);
      down.value = place(event.clientY - box.top - frame.y);
      choose();
    },
  }]);

  function drawPicture() {
    picture.clear();
    frame = image.fit(picture);
    const c = picture.context;
    const [x, y] = [frame.x + (across.value + 0.5) * frame.scale, frame.y + (down.value + 0.5) * frame.scale];
    for (const [color, width] of [["#000000", 5], ["#ffffff", 2]]) {
      c.strokeStyle = color;
      c.lineWidth = width;
      c.beginPath();
      c.arc(x, y, 7, 0, 7);
      c.moveTo(x - 14, y);
      c.lineTo(x - 7, y);
      c.moveTo(x + 7, y);
      c.lineTo(x + 14, y);
      c.stroke();
    }
  }

  function drawRoom() {
    room.clear();
    for (let i = 0; i < walls.length; i += 5) {
      const paint = hex(walls[i + 4]);
      const inFront = i === 20;
      const lamp = paint === "#ffffff";
      room.polygon(walls.slice(i, i + 4), {
        fill: inFront ? undefined : fade(paint, lamp ? 1 : i > 25 ? 0.55 : 0.22),
        stroke: lamp ? colors.ink : colors.shape, width: lamp ? 2 : 1, lift: i > 25 ? 0 : -9,
      });
    }
    for (let i = 0; i < balls.length; i += 5) {
      room.ball(balls.slice(i, i + 3), balls[i + 3], balls[i + 4] ? colors["seq-0"] : colors.shape, { alpha: balls[i + 4] ? 0.55 : 0.8 });
    }
    paths.forEach((path, i) => i !== chosen && drawPath(path, path.steps.length, false));
    drawPath(paths[chosen], steps.step, true);
    room.flush();
  }

  function drawPath(path, count, main) {
    const color = path.light > 0 ? colors.s2 : colors.muted;
    path.steps.slice(0, count).forEach((s, k) => {
      const lift = main ? 30 : 20;
      // The eye is far away on the left, so only show the end of the first flight.
      const from = k === 0 ? mixPoint(s.from, s.to, 0.35) : s.from;
      if (s.kind === ASKED) {
        if (main) room.line(from, s.to, s.light > 0 ? colors.s1 : fade(colors.s1, 0.45), s.light > 0 ? 2.5 : 1.5, { dash: s.light > 0 ? [] : [3, 6], lift });
        return;
      }
      const to = s.kind === MISS ? mixPoint(s.from, s.to, 0.5) : s.to;
      room.line(from, to, main ? color : fade(color, 0.3), main ? 3.5 : 1.2, { lift, dash: s.kind === MISS ? [4, 6] : [] });
      if (main && s.kind !== MISS) room.dot(to, 4.5, color, { lift: lift + 1 });
    });
  }

  function explain() {
    const path = paths[chosen];
    const step = path.steps[steps.step - 1];
    if (!step) return `Path ${skip + chosen + 1} starts at the eye, which is far away on the left.`;
    const bounce = path.steps.slice(0, steps.step).filter((s) => s.kind !== ASKED).length;
    if (step.kind === ASKED) {
      return step.light > 0
        ? `Ask the lamp: the way to a random point of it is free. The pixel gets ${digits(step.light, 2)}.`
        : "Ask the lamp: something is in the way, or the lamp is on the other side of the surface. No light from here.";
    }
    if (step.kind === LAMP) {
      return step.light > 0
        ? `Hit ${bounce}: the lamp itself. The pixel gets ${digits(step.light, 2)}, and the path ends.`
        : `Hit ${bounce}: the lamp by chance. It was already asked, so it must not count twice. The path ends.`;
    }
    if (step.kind === MISS) return "The path leaves through the open side of the room, where it is dark.";
    const end = steps.step === path.steps.length ? " Then chance ends the path, because a part of the light is lost at each hit." : "";
    return `Hit ${bounce}: ${PLACES[step.kind]}.${end}`;
  }

  choose();
  let measured = 0;
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (measured < PASSES) {
        const start = performance.now();
        do tracer.add(500);
        while (performance.now() - start < 8);
        measured = tracer.passes();
        image.rgb(tracer.pixels());
        picture.dirty = true;
      }
      if (dirty || picture.dirty) {
        drawPicture();
        picture.dirty = false;
      }
      steps.tick(dt);
      if (dirty || room.dirty) {
        drawRoom();
        say(explain());
        dirty = room.dirty = false;
      }
    },
  };
}

const average = (paths) => paths.reduce((sum, p) => sum + p.light, 0) / paths.length;
const mixPoint = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
