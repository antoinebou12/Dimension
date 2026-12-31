// Fire, smoke, sparks and snow from the same particles, with a switch for each stage.

import { iconButton } from "../icons.js";
import { SIDE, ParticleCard } from "../particle-card.js";
import { Stopwatch, caption, choice, controls, readouts, stage } from "../ui.js";
import { View, colors, fade } from "../view.js";

/**
 * How each kind looks: its light, its size at the start and at the end for 50,000 particles, five steps of
 * color with opacity, and how much it glows instead of covering what is behind.
 */
const KINDS = {
  fire: {
    sheet: "puffs", sizes: [0.05, 0.034], soft: 0.09, shaded: 0,
    sky: [0.05, 0.06, 0.1], sun: [0.03, 0.03, 0.05], lamp: [1.5, 0.62, 0.17], lampPlace: [0, 0.6, 0.1],
    ramp: [[1, 0.5, 0.16, 0], [1, 0.42, 0.09, 0.27], [0.95, 0.2, 0.03, 0.2], [0.35, 0.06, 0.02, 0.12], [0.05, 0.05, 0.05, 0]],
    glow: [1, 1, 0.95, 0.6, 0.2],
    lacks: { trails: "Trails are for things that fly fast." },
    text: "Hot gas rises, and the swirls tear it into tongues. The colors glow: each particle adds light, so many of them on top of each other are almost white.",
  },
  smoke: {
    sheet: "puffs", sizes: [0.028, 0.115], soft: 0.16, shaded: 1,
    sky: [0.42, 0.5, 0.62], sun: [0.6, 0.55, 0.46], lamp: [0, 0, 0], lampPlace: [0, 1, 0],
    ramp: [[0.3, 0.3, 0.32, 0], [0.42, 0.42, 0.44, 0.17], [0.55, 0.55, 0.58, 0.1], [0.66, 0.67, 0.7, 0.05], [0.72, 0.73, 0.76, 0]],
    glow: [0, 0, 0, 0, 0],
    lacks: { trails: "Trails are for things that fly fast." },
    text: "Smoke covers what is behind it, so the order matters. The puffs grow and get thinner until nobody notices that they vanish.",
  },
  sparks: {
    sheet: null, sizes: [0.012, 0.005], soft: 0, shaded: 0,
    sky: [0.04, 0.045, 0.06], sun: [0.05, 0.05, 0.06], lamp: [0.7, 0.36, 0.12], lampPlace: [-0.8, 0.8, 0.2],
    ramp: [[1, 0.85, 0.55, 1], [1, 0.62, 0.2, 1], [1, 0.36, 0.06, 0.9], [0.75, 0.13, 0.02, 0.6], [0.2, 0.02, 0.01, 0]],
    glow: [1, 1, 1, 1, 1],
    lacks: {
      sorted: "Sparks only add light, and a sum does not care about the order.",
      moves: "One round spot is enough for a spark.",
      soft: "Sparks are too small to show an edge.",
    },
    text: "Sparks are heavy, so they fly in arcs and jump from the floor. Their trails go through the last places of each spark.",
  },
  snow: {
    sheet: "flakes", sizes: [0.018, 0.018], soft: 0.02, shaded: 0,
    sky: [0.2, 0.27, 0.4], sun: [0.32, 0.36, 0.46], lamp: [0, 0, 0], lampPlace: [0, 1, 0],
    ramp: [[0.92, 0.95, 1, 0], [0.92, 0.95, 1, 0.95], [0.92, 0.95, 1, 0.95], [0.92, 0.95, 1, 0.9], [0.92, 0.95, 1, 0]],
    glow: [0, 0, 0, 0, 0],
    lacks: { trails: "Trails are for things that fly fast.", moves: "A flake keeps its shape. Each one takes one of 16 pictures." },
    text: "Flakes start in a flat box above the picture, sink slowly, and stay where they land until their life is over.",
  },
};
const STAGES = [
  ["swirls", "Swirls", "Without swirls, all particles fly the same way, and the picture looks dead."],
  ["ages", "Change with age", "Without a change of size and color, new particles pop up and old ones vanish at once."],
  ["faces", "Turn to the eye", "The cards all face the same way now. Turn the view, and you see how thin they are."],
  ["pictures", "Pictures", "Each particle is a plain square now."],
  ["moves", "Moving pictures", "Each particle keeps one picture for its whole life, so the puffs no longer dissolve."],
  ["sorted", "Far ones first", "The cards are drawn in any order, so far ones cover near ones. Look at the edges of the smoke while you turn the view."],
  ["soft", "Soft edges at things", "Where a card cuts into the floor or the ball, you see a hard line."],
  ["trails", "Trails", "Each spark is only a dot now."],
  ["together", "All in one call", "Each particle is a call of its own now. The picture is the same, but look at the time."],
];
/** One call per particle is slow, so there are never more than this many. */
const MOST_CALLS = 50_000;
const COUNT = 50_000;
/** So many are drawn at first, to see how fast the device is. */
const TRIAL = 3000;
const ms = (v) => (v === null ? "not measured" : `${v.toFixed(1)} ms`);

export function mount(root, { ParticlePool, particleSheet }) {
  const kind = choice(root, "Kind", [["fire", "Fire"], ["smoke", "Smoke"], ["sparks", "Sparks"], ["snow", "Snow"]], "fire", () => start());
  const canvas = stage(root, "Particles on a floor with a ball and a box. Drag to turn.", "tall grab");
  const view = new View(canvas, { target: [0, 0.95, 0], fit: [1.75, 1.15], yaw: 0.35, pitch: 0.2 });
  const strip = new View(stage(root, "One particle from its start to its end", "lane"), { flat: true });
  const say = caption(root);
  const switches = controls(root);
  const boxes = Object.fromEntries(STAGES.map(([id, name, without]) => [id, switches.toggle(name, true, (on) => {
    say(on ? KINDS[kind.value].text : without);
    if (id === "swirls") air();
    card.forget();
  })]));
  const bar = controls(root);
  const count = bar.slider("Particles", { min: 10, max: 18, step: 0.5, value: Math.log2(COUNT), format: (v) => rounded(v).toLocaleString("en") }, () => {
    picked = true;
    start();
  });
  const wind = bar.slider("Wind", { min: -1, max: 1, step: 0.05, value: 0.1, format: (v) => `${v.toFixed(2)} m/s` }, () => air());
  const pause = iconButton(bar, "pause", "Pause or go on", () => {
    paused = !paused;
    pause.classList.toggle("held", paused);
  });
  const numbers = readouts(root, { move: "Move all", sort: "Sort all", draw: "Send and draw", card: "Graphics card", size: "Pixels", calls: "Calls for drawing", rate: "New ones per second" });
  const watches = { move: new Stopwatch(), sort: new Stopwatch(), draw: new Stopwatch() };
  const sheets = {};

  let pool = null;
  let card = null;
  /** True after the visitor has set the number of particles. Before that, the device decides. */
  let picked = false;
  /** How many particles of each kind this device can draw. */
  const limits = {};
  let paused = false;
  let shown = 1;
  let since = 0;

  /** 2^k as a round number. The slider starts at exactly 50,000. */
  function rounded(v) {
    const exact = 2 ** v;
    const unit = 10 ** Math.floor(Math.log10(exact) - 0.5);
    return Math.round(exact / unit) * unit;
  }

  /** Fewer particles are larger, so that they cover the same area. */
  const larger = (total) => Math.min(6, Math.sqrt(COUNT / total));

  const air = () => pool.setAir(wind.value, boxes.swirls.checked ? 1 : 0);

  function start() {
    const name = kind.value;
    const { sheet, lacks, text } = KINDS[name];
    for (const [id] of STAGES) {
      boxes[id].disabled = id in lacks;
      boxes[id].parentElement.title = lacks[id] ?? "";
    }
    pool?.free();
    pool = new ParticlePool(name, TRIAL);
    card ??= new ParticleCard(view, pool.ball());
    if (sheet) card.pictures((sheets[sheet] ??= particleSheet(sheet, SIDE)));
    limits[name] ??= card.measure(KINDS[name], { ...used(), together: true }, pool.data(), larger(TRIAL));
    const slow = !picked && limits[name] < COUNT / 2;
    if (!picked) count.value = slow ? Math.floor(2 * Math.log2(limits[name])) / 2 : Math.log2(COUNT);
    pool.free();
    pool = new ParticlePool(name, rounded(count.value));
    card.forget();
    air();
    for (const watch of Object.values(watches)) watch.value = 0;
    say(slow ? `${text} This device draws slowly, so there are fewer particles, and each one is larger.` : text);
    drawLife();
    shown = 1;
  }

  const used = () => Object.fromEntries(STAGES.map(([id]) => [id, boxes[id].checked && !boxes[id].disabled]));

  /** The cards of one particle side by side, as the graphics card would draw them. */
  function drawLife() {
    strip.clear();
    const c = strip.context;
    const { sheet, ramp, glow, sizes, shaded } = KINDS[kind.value];
    const bytes = sheet && sheets[sheet];
    const steps = Math.max(6, Math.min(14, Math.floor(strip.width / 62)));
    const wide = (strip.width - 28) / steps;
    const most = 0.46 * Math.min(wide, strip.height - 40) / Math.max(...sizes);
    const [lo, hi] = [18, strip.height - 26];
    const dark = kind.value !== "smoke";
    c.fillStyle = dark ? "#14161c" : "#7f95b5";
    c.fillRect(0, 0, strip.width, strip.height - 22);
    const picture = document.createElement("canvas");
    [picture.width, picture.height] = [SIDE, SIDE];
    const pen = picture.getContext("2d");
    for (let i = 0; i < steps; i++) {
      const age = (i + 0.5) / steps;
      const at = Math.min(3.999, 4 * age);
      const mixed = ramp[Math.floor(at)].map((v, k) => v + (ramp[Math.floor(at) + 1][k] - v) * (at % 1));
      const image = pen.createImageData(SIDE, SIDE);
      // Snow takes one picture for its whole life.
      const frame = sheet === "puffs" ? Math.round(15 * age) : 5;
      const [column, row] = [frame % 4, Math.floor(frame / 4)];
      // One particle is almost invisible, so all of them are shown stronger, by the same factor.
      const strong = 0.95 / Math.max(...ramp.map((step) => step[3]));
      for (let y = 0; y < SIDE; y++) {
        for (let x = 0; x < SIDE; x++) {
          const from = 2 * ((row * SIDE + y) * 4 * SIDE + column * SIDE + x);
          const [u, v] = [(2 * (x + 0.5)) / SIDE - 1, (2 * (y + 0.5)) / SIDE - 1];
          const solid = bytes ? bytes[from] / 255 : Math.max(0, 1 - u * u - v * v) ** 2;
          const light = shaded ? 0.4 + (0.75 * bytes[from + 1]) / 255 : 1;
          image.data.set([...mixed.slice(0, 3).map((m) => 255 * Math.min(1, m * light)), 255 * Math.min(1, solid * mixed[3] * strong)], 4 * (y * SIDE + x));
        }
      }
      pen.putImageData(image, 0, 0);
      const size = 2 * most * (sizes[0] + (sizes[1] - sizes[0]) * Math.sqrt(age));
      const [x, y] = [14 + (i + 0.5) * wide, (lo + hi) / 2 - 6];
      c.globalCompositeOperation = glow[1] > 0.5 ? "lighter" : "source-over";
      c.drawImage(picture, x - size / 2, y - size / 2, size, size);
    }
    c.globalCompositeOperation = "source-over";
    c.font = "12px system-ui, sans-serif";
    c.fillStyle = colors.muted;
    for (const [text, align, x] of [["Start", "left", 2], ["The life of one particle", "center", strip.width / 2], ["End", "right", strip.width - 2]]) {
      c.textAlign = align;
      c.fillText(text, x, strip.height - 6);
    }
    c.strokeStyle = fade(colors.muted, 0.5);
  }

  start();
  return {
    redraw: () => (strip.dirty = true),
    frame(dt) {
      if (strip.dirty) {
        strip.dirty = false;
        drawLife();
      }
      const stages = used();
      const { value } = kind;
      if (!paused) watches.move.run(() => pool.step(dt));
      const total = rounded(count.value);
      if (total > MOST_CALLS) stages.together = true;
      if (stages.sorted) {
        const [sy, cy, sp, cp] = [Math.sin(view.yaw), Math.cos(view.yaw), Math.sin(view.pitch), Math.cos(view.pitch)];
        watches.sort.run(() => pool.sort(-cp * sy, -sp, -cp * cy));
      } else pool.unsort();
      since += dt;
      const next = !paused && since > 0.012;
      if (next) since = 0;
      const calls = watches.draw.run(() => {
        card.send(pool.data(), next);
        return card.draw(KINDS[value], stages, larger(total));
      });
      shown += dt;
      if (shown < 0.4) return;
      shown = 0;
      numbers.set({
        move: ms(watches.move.value),
        sort: stages.sorted ? ms(watches.sort.value) : "not needed",
        draw: ms(watches.draw.value),
        card: ms(card.spent),
        size: `${card.canvas.width} × ${card.canvas.height}`,
        calls: calls.toLocaleString("en"),
        rate: Math.round(pool.rate()).toLocaleString("en"),
      });
    },
  };
}
