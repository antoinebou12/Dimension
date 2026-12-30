// Light that meets a plate, seen from the side: every line is what the path tracer does.

import { View, colors, draggable, fade, mix } from "../view.js";
import { letters } from "../flat.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const COUNT = 1500;
const SHOWN = 90;
const FAR = 21;
/** Millimeters per second of the dots. */
const SPEED = 26;
const MADE = [["glass", "Glass"], ["green-glass", "Green glass"], ["mirror", "Silver mirror"], ["gold", "Gold"], ["pottery", "Glazed pottery"], ["wax", "Wax (a guess)"], ["paper", "Paper"]];
const SOLID = ["mirror", "gold", "pottery", "paper"];
/** How a path can end, in the order of Rust. */
const ENDS = [["reflected", "s1", "Reflected at once"], ["back", "s2", "Back out after a way inside"], ["through", "s3", "Out on another side"], ["swallowed", "muted", "Swallowed"]];
const LIGHTS = [["0", "Red"], ["1", "Green"], ["2", "Blue"]];

export function mount(root, wasm) {
  const { MaterialPaths, plateSize, smoothSurface, freePaths, measuredIndex, measuredMaterials } = wasm;
  const color = choice(root, "Color of the light", LIGHTS.map(([id, name]) => [id, `${name} light`]), "0", () => compute());
  const view = new View(stage(root, "A plate from the side, with the paths of light. Drag the lamp or the point it aims at.", "tall"), {
    flat: true, target: [0, 2.6, 0], fit: [27, 14.5],
  });
  legend(root, ENDS.map(([, tone, name]) => [tone, name]));
  const say = caption(root);
  const bar = controls(root);
  const measured = measuredMaterials();
  const what = bar.select("Material", [...MADE.slice(0, 2), ...measured.map((name) => [name, `${name} (measured)`]), ...MADE.slice(2)], "glass", () => compute());
  const angle = bar.slider("Angle of the light", { min: 0, max: 89, value: 50, format: (v) => `${v}°` }, () => compute());
  const roughness = bar.slider("Roughness", { min: 0, max: 1, step: 0.05, value: 0, format: (v) => v.toFixed(2) }, () => compute());
  const index = bar.slider("Index of refraction", { min: 1, max: 2.5, step: 0.05, value: 1.5, format: (v) => v.toFixed(2) }, () => compute());
  const side = bar.toggle("Into the left side", false, () => ((aim = side.checked ? 0 : -7), compute()));
  const out = readouts(root, { ...Object.fromEntries(ENDS.map(([id, , name]) => [id, name])), formula: "Reflected, by Fresnel", turns: "Turns inside" });

  const [wide, high] = plateSize();
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const lines = document.createElement("canvas");
  let aim = -7;
  let paths = [];
  let time = 0;
  let stale = true;

  /** The point that the lamp aims at, and the lamp, which moves on a circle around it. */
  function beam() {
    const turn = (angle.value * Math.PI) / 180;
    const [to, away] = side.checked
      ? [[-wide, aim], [-Math.cos(turn), Math.sin(turn)]]
      : [[aim, high], [-Math.sin(turn), Math.cos(turn)]];
    const far = side.checked ? 6.5 : 8.5;
    return { to, from: to.map((v, i) => v + far * away[i]) };
  }

  function compute() {
    const { from, to } = beam();
    const name = what.value;
    const known = measuredIndex(name);
    if (known) index.value = known;
    const bends = index.value;
    index.input.disabled = Boolean(known) || ["mirror", "gold", "paper"].includes(name);
    roughness.input.disabled = ["mirror", "paper"].includes(name);
    const result = new MaterialPaths(name, roughness.value, bends, Number(color.value), new Float64Array([...from, ...to]), COUNT, SHOWN);
    paths = read(result.lines());
    const shares = result.shares();
    const turns = result.turns();
    result.free();
    const [formula, inside, limit] = smoothSurface(angle.value, bends);
    const share = (v) => `${(100 * v).toFixed(1)}%`;
    out.set({
      ...Object.fromEntries(ENDS.map(([id], i) => [id, share(shares[i])])),
      formula: ["mirror", "gold", "paper"].includes(name) ? "–" : share(formula),
      turns: digits(turns, 3),
    });
    explain({ name, turns, inside, limit, shares });
    stale = view.dirty = true;
  }

  function explain({ name, turns, inside, limit, shares }) {
    const way = freePaths(name, Number(color.value));
    if (name === "mirror") return say("A mirror sends the light on in exactly one direction, at the same angle as it came.");
    if (name === "gold") return say(roughness.value ? "A rough metal is made of tiny mirrors that point in many directions. Light can hit several of them before it gets away." : "Smooth gold is a mirror that swallows blue light. Make it rough.");
    if (name === "paper") return say("Light leaves paper in all directions, no matter where it came from. This is called diffuse.");
    if (name === "pottery") return say("The clear coat reflects a part. The rest hits the paint below, and may bounce up and down between paint and coat before it gets out.");
    if (Number.isFinite(way[0])) {
      return say(`This light goes ${digits(way[0], 2)} mm on average until a particle sends it in another direction, and ${digits(way[1], 2)} mm until it is swallowed. It turns ${digits(turns, 2)} times on average, and ${Math.round(100 * shares[1])}% find a way back out.`);
    }
    if (roughness.value) return say("Behind a rough surface, each path has its own direction. This is why you cannot see clearly through frosted glass.");
    if (side.checked) {
      const top = 90 - inside;
      return say(top > limit
        ? `The light meets the top from inside at ${Math.round(top)}°. Beyond ${limit.toFixed(1)}°, no light gets out at all. This is total reflection, and it keeps light inside a glass fiber.`
        : `The light meets the top from inside at ${Math.round(top)}°, which is less than ${limit.toFixed(1)}°, so a part gets out. Raise the index of refraction.`);
    }
    say(`Light slows down in glass, so it bends from ${angle.value}° to ${inside.toFixed(1)}°. At each surface, chance decides if a path is reflected or goes through. ${name === "glass" ? "Raise the angle to see the reflection grow." : "On its way, red and blue light get swallowed."}`);
  }

  function read(flat) {
    const list = [];
    for (let i = 0; i < flat.length; ) {
      const [end, count] = [flat[i], flat[i + 1]];
      const points = flat.subarray(i + 2, i + 2 + 2 * count);
      const lengths = [0];
      for (let k = 1; k < count; k++) {
        lengths.push(lengths[k - 1] + Math.hypot(points[2 * k] - points[2 * k - 2], points[2 * k + 1] - points[2 * k - 1]));
      }
      if (end !== 3) lengths[count - 1] = Math.min(lengths[count - 1], lengths[count - 2] + FAR);
      list.push({ end, points, lengths, start: 0.37 * list.length });
      i += 2 + 2 * count;
    }
    return list;
  }

  const on = (x, y) => view.project([x, y, 0]).slice(0, 2);

  /** The paths change rarely, so they are drawn once and kept. */
  function drawLines() {
    [lines.width, lines.height] = [view.canvas.width, view.canvas.height];
    const c = lines.getContext("2d");
    c.setTransform(view.context.getTransform());
    const solid = SOLID.includes(what.value);
    const scatters = Number.isFinite(freePaths(what.value, Number(color.value))[0]);
    const [x, y] = on(-wide, high);
    c.fillStyle = mix(colors.stage, solid ? colors.shape : colors.s1, solid ? 0.9 : scatters ? 0.2 : 0.12);
    c.strokeStyle = colors.shape;
    c.lineWidth = 1.5;
    c.beginPath();
    c.rect(x, y, 2 * wide * view.scale, 2 * high * view.scale);
    c.fill();
    c.stroke();
    Object.assign(c, { lineJoin: "round", lineCap: "round", lineWidth: scatters ? 1 : 1.6 });
    for (const { end, points } of paths) {
      c.strokeStyle = fade(colors[ENDS[end][1]], scatters ? 0.3 : 0.22);
      c.beginPath();
      // The way from the lamp is the same for all, and it is drawn once below.
      for (let k = 1; k < points.length / 2; k++) c.lineTo(...on(points[2 * k], points[2 * k + 1]));
      c.stroke();
    }
  }

  function drawDots(c) {
    for (const { end, points, lengths, start } of paths) {
      const total = lengths.at(-1);
      let way = (time * SPEED - start * 4) % (total + 12);
      if (way < 0 || way > total) continue;
      let k = 1;
      while (lengths[k] < way) k++;
      way = (way - lengths[k - 1]) / Math.max(1e-9, Math.hypot(points[2 * k] - points[2 * k - 2], points[2 * k + 1] - points[2 * k - 1]));
      const [x, y] = on(points[2 * k - 2] + way * (points[2 * k] - points[2 * k - 2]), points[2 * k - 1] + way * (points[2 * k + 1] - points[2 * k - 1]));
      c.fillStyle = colors[ENDS[end][1]];
      c.beginPath();
      c.arc(x, y, 2.6, 0, 7);
      c.fill();
    }
  }

  function draw() {
    view.dirty = false;
    view.clear();
    if (stale) drawLines();
    stale = false;
    const { context: c } = view;
    c.save();
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.drawImage(lines, 0, 0);
    c.restore();
    const { from, to } = beam();
    const [p, q] = [on(...from), on(...to)];
    const normal = side.checked ? [-5, 0] : [0, 5];
    c.setLineDash([5, 4]);
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.2;
    c.beginPath();
    c.moveTo(...q);
    c.lineTo(...on(to[0] + normal[0], to[1] + normal[1]));
    c.stroke();
    c.setLineDash([]);
    c.strokeStyle = colors.ink;
    c.lineWidth = 2.5;
    c.beginPath();
    c.moveTo(...p);
    c.lineTo(...q);
    c.stroke();
    drawDots(c);
    view.dot([...from, 0], 10, colors[["bad", "good", "low"][Number(color.value)]]);
    view.dot([...to, 0], 5, colors.ink);
    view.flush();
    letters(c, `${2 * high} mm`, ...on(wide - 0.7, 0), { align: "right", color: colors["ink-2"], size: 12, weight: 500 });
  }

  const clamp = (v, low, most) => Math.max(low, Math.min(most, v));
  draggable(view, () => {
    const { from, to } = beam();
    return [
      {
        at: [...from, 0],
        reach: 34,
        move: ([x, y]) => {
          const [dx, dy] = [x - to[0], y - to[1]];
          const turn = side.checked ? Math.atan2(dy, -dx) : Math.atan2(-dx, dy);
          angle.value = Math.round(clamp((turn * 180) / Math.PI, 0, 89));
          compute();
        },
      },
      {
        at: [...to, 0],
        reach: 24,
        move: ([x, y]) => {
          aim = side.checked ? clamp(y, 0.5 - high, high - 0.5) : clamp(x, 1 - wide, wide - 1);
          compute();
        },
      },
    ];
  });

  compute();
  return {
    redraw: () => (stale = view.dirty = true),
    frame(dt) {
      if (still && !view.dirty) return;
      time += Math.min(dt, 0.1);
      draw();
    },
  };
}
