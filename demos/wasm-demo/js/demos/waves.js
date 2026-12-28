// A flat tank of water. Every pixel of the visible part is one cell of the grid, one millimeter wide.

import { View, colors, draggable, fade, rgb } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { blueToRed, strokePath } from "../fields.js";

/** Cells of the grid. The outer 50 on each side are beaches, and they are not visible. */
const [W, H] = [400, 260];
const BEACH = 50;
const HALF = [W / 2 - BEACH, H / 2 - BEACH];
/** Speed of the waves in mm/s, and steps of the simulation per second on the screen. */
const SPEED = 250;
const PACE = 170;

const SCENES = {
  sources: { name: "Two sources", frequency: 20, column: 320, sliders: ["spacing"] },
  slits: { name: "Two slits", frequency: 20, column: 320, sliders: ["spacing", "wide"] },
  slab: { name: "Slower water", frequency: 14, sliders: ["angle", "slow"] },
  lens: { name: "Lens", frequency: 16, column: 185, sliders: ["slow", "line"] },
  moving: { name: "Moving source", frequency: 14, sliders: ["drift"] },
};
const LABELS = {
  sources: { found: "First bright band from the middle, measured", formula: "From the formula" },
  slits: { found: "First bright band from the middle, measured", formula: "From the formula" },
  slab: { found: "Angle behind the edge, measured", formula: "Law of Snell" },
  lens: { found: "Highest waves on the line", formula: "Without the lens" },
  moving: { found: "Wavelength in front, measured", formula: "Law of Doppler", back: "Behind, measured", other: "Law of Doppler, behind" },
};
/** Places of the two sources and of the wall with the slits, middle of the slanted edge, and middle, radius and thickness of the lens. */
const SOURCE = 70;
const WALL = 110;
const EDGE = 160;
const LENS = [130, 70, 40];

export function mount(root, { WaveTank, brightPlaces, snellAngle, dopplerWavelength }) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([id, s]) => [id, s.name]), "sources", () => arrange());
  const canvas = stage(root, "Waves in a tank of water, seen from above", "wide");
  legend(root, [["low", "Crest"], ["high", "Trough"], ["ink", "Mean strength on the dashed line"], ["s2", "Places from the formula"]]);
  const blocks = Object.fromEntries(Object.entries(LABELS).map(([id, labels]) => {
    const block = h("div");
    root.append(block);
    return [id, { block, numbers: readouts(block, { [`${id}-wave`]: "Wavelength", ...prefix(id, labels) }) }];
  }));
  const say = caption(root);
  const bar = controls(root);
  const mm = (v) => `${v} mm`;
  const sliders = {
    frequency: bar.slider("Frequency", { min: 8, max: 22, value: 20, format: (f) => `${f} Hz` }, (f) => {
      tank.setFrequency(f);
      place();
    }),
    spacing: bar.slider("Distance of the two", { min: 20, max: 90, step: 2, value: 50, format: mm }, () => build()),
    wide: bar.slider("Width of a slit", { min: 4, max: 30, step: 2, value: 8, format: mm }, () => build()),
    angle: bar.slider("Angle of the edge", { min: 0, max: 60, step: 5, value: 45, format: (a) => `${a}°` }, () => build()),
    slow: bar.slider("Speed in the slow part", { min: 0.5, max: 1, step: 0.05, value: 0.6, format: (s) => `${Math.round(100 * s)}%` }, () => build()),
    line: bar.slider("Place of the line", { min: 170, max: 320, step: 5, value: 185, format: (x) => mm(x - LENS[0]) }, () => measure()),
    drift: bar.slider("Speed of the source", { min: 0, max: 350, step: 10, value: 90, format: (v) => `${v} mm/s` }, () => build()),
  };
  const drawing = bar.toggle("Draw walls", false, (on) => canvas.classList.toggle("paint", on));
  bar.button("Calm water", () => build());

  const view = new View(canvas, { flat: true, fit: HALF });
  const pixels = new Pixels(W, H);
  const tank = new WaveTank(W, H);
  /** A place of the grid in the coordinates of the view, where y goes up. */
  const at = (x, y) => [x - W / 2, H / 2 - y, 0];
  let table = blueToRed();
  let wait = 0;
  let since = 0;
  let dirty = true;

  function arrange() {
    const { frequency, sliders: used, column } = SCENES[scene.value];
    for (const [name, slider] of Object.entries(sliders)) slider.input.parentElement.hidden = name !== "frequency" && !used.includes(name);
    for (const [id, { block }] of Object.entries(blocks)) block.hidden = id !== scene.value;
    sliders.frequency.value = frequency;
    if (scene.value === "lens") sliders.line.value = column;
    build();
  }

  function build() {
    const gap = sliders.spacing.value / 2;
    const slow = sliders.slow.value;
    tank.clear();
    tank.setFrequency(sliders.frequency.value);
    if (scene.value === "slits") tank.slits(WALL, new Float64Array([H / 2 - gap, sliders.wide.value, H / 2 + gap, sliders.wide.value]));
    if (scene.value === "slab") tank.slab(EDGE, H / 2, sliders.angle.value, slow);
    if (scene.value === "lens") tank.lens(LENS[0], H / 2, LENS[1], LENS[2], slow);
    place();
    blocks[scene.value].numbers.set(prefix(scene.value, { found: "–", back: "–", formula: "–", other: "–" }, LABELS[scene.value]));
    say({
      sources: "Drag a source. Where the two ways differ by a whole wavelength, crests meet crests, and the waves are strong. In between, they cancel.",
      slits: "Straight waves meet a wall with two slits. Each slit works like a new source, so you get the same bright bands.",
      slab: "Behind the edge, the waves are slower. They get shorter, but they still have to fit together at the edge, so they must turn.",
      lens: "The waves are slower inside the lens, and it is thickest in the middle. So the middle falls behind, and the waves run to one point. Move the line to find it.",
      moving: sliders.drift.value < SPEED
        ? "The source follows its own waves. In front of it they are short, and behind it they are long."
        : "The source is faster than its waves of 250 mm/s. They pile up along two lines, like behind a ship or a supersonic plane.",
    }[scene.value]);
  }

  /** Puts the sources and the measurement to their places. The wavelength changes their strength. */
  function place() {
    const gap = sliders.spacing.value / 2;
    if (scene.value === "sources") tank.setSources(new Float64Array([SOURCE, H / 2 - gap, SOURCE, H / 2 + gap]));
    else if (scene.value === "moving") tank.setSources(new Float64Array([sliders.drift.value ? BEACH + 5 : W / 2, H / 2]));
    else tank.setStraight(BEACH + 4);
    measure();
  }

  function measure() {
    tank.measure(scene.value === "lens" ? sliders.line.value : SCENES[scene.value].column ?? 0, 255, 115, 320, 185);
    since = 0;
    dirty = true;
  }

  const column = () => (scene.value === "lens" ? sliders.line.value : SCENES[scene.value].column);
  const formula = () => brightPlaces(SCENES.slits.column - (scene.value === "sources" ? SOURCE : WALL), sliders.spacing.value, tank.wavelength);

  function report() {
    const set = (values) => blocks[scene.value].numbers.set(prefix(scene.value, values));
    set({ wave: `${digits(tank.wavelength)} mm` });
    // The waves need some time to get to the place of the measurement.
    const ready = since > 900;
    if (scene.value === "sources" || scene.value === "slits") {
      const first = formula()[1];
      const inside = first < HALF[1] - 4;
      const bands = Array.from(tank.brightBands(), (y) => Math.abs(y - H / 2)).filter((d) => Math.abs(d - first) < 0.3 * first);
      const mean = bands.reduce((a, b) => a + b, 0) / bands.length;
      set({ found: ready && inside && bands.length ? `${mean.toFixed(1)} mm` : "–", formula: inside ? `${first.toFixed(1)} mm` : "outside" });
    } else if (scene.value === "slab") {
      const a = sliders.angle.value;
      set({ found: ready ? `${(a + tank.direction()).toFixed(1)}°` : "–", formula: `${snellAngle(a, 1, sliders.slow.value).toFixed(1)}°` });
    } else if (scene.value === "lens") {
      const highest = Math.sqrt(2 * Math.max(...tank.brightness().subarray(BEACH, H - BEACH)));
      set({ found: ready ? `${highest.toFixed(1)} times as high` : "–", formula: "1" });
    } else {
      const drift = sliders.drift.value;
      const x = tank.sources()[0];
      const front = tank.wavelengthAlong(H / 2, Math.ceil(x) + 12, W - BEACH);
      const back = tank.wavelengthAlong(H / 2, BEACH, Math.max(BEACH + 1, Math.floor(x) - 12));
      if (since > 250 && front > 0 && x < 290 && drift < SPEED) set({ found: `${front.toFixed(1)} mm` });
      if (since > 250 && back > 0 && x > 140 && drift < SPEED) set({ back: `${back.toFixed(1)} mm` });
      set({
        formula: drift < SPEED ? `${dopplerWavelength(tank.wavelength, drift).toFixed(1)} mm` : "no waves in front",
        other: drift < SPEED ? `${dopplerWavelength(tank.wavelength, -drift).toFixed(1)} mm` : "–",
      });
    }
  }

  // A drag moves both sources, so that they stay in the middle of the tank.
  draggable(view, () => (scene.value !== "sources" || drawing.checked ? [] : [1, -1].map((side) => ({
    at: at(SOURCE, H / 2 - (side * sliders.spacing.value) / 2), reach: 30, move: ([, y]) => {
      const wanted = Math.min(90, Math.max(20, 2 * Math.round(side * y)));
      if (wanted === sliders.spacing.value) return;
      sliders.spacing.value = wanted;
      place();
    },
  }))));

  let last = null;
  const paint = (e) => {
    const [x, y] = view.unproject(e, [0, 0, 0]);
    const now = [x + W / 2, H / 2 - y];
    const from = last ?? now;
    const n = Math.ceil(Math.hypot(now[0] - from[0], now[1] - from[1]) / 2) || 1;
    for (let i = 1; i <= n; i++) tank.brush(from[0] + ((now[0] - from[0]) * i) / n, from[1] + ((now[1] - from[1]) * i) / n, 2.2, 0);
    last = now;
  };
  canvas.addEventListener("pointerdown", (e) => {
    if (!drawing.checked) return;
    canvas.setPointerCapture(e.pointerId);
    paint(e);
  });
  canvas.addEventListener("pointermove", (e) => last && paint(e));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (last = null));

  function draw() {
    view.clear();
    const [left, top] = view.project(at(0, 0));
    pixels.rgba(tank.picture(1.3, table, new Uint8Array(rgb(colors.ink).map(Math.round))));
    pixels.draw(view.context, left, top, W * view.scale, H * view.scale, { smooth: true });
    if (scene.value === "slab") drawSlab();
    if (scene.value === "lens") drawLens();
    if (column()) drawStrength();
    if (["sources", "moving"].includes(scene.value)) {
      const places = tank.sources();
      for (let i = 0; i < places.length; i += 2) view.dot(at(places[i], places[i + 1]), 7, colors.s3, { lift: 5 });
    }
    view.flush();
  }

  /** The mean strength of the waves on the dashed line, as a curve to its right. */
  function drawStrength() {
    const x = column();
    const strong = tank.brightness();
    const most = Math.max(0.12, ...strong);
    const curve = Array.from({ length: 2 * HALF[1] + 1 }, (_, i) => at(x + (26 * strong[BEACH + i]) / most, BEACH + i));
    view.line(at(x, 0), at(x, H), colors.ink, 1.5, { dash: [4, 4], lift: 2 });
    view.polygon([at(x, BEACH), ...curve, at(x, H - BEACH)], { fill: fade(colors.ink, 0.18), lift: 2 });
    strokePath(view, curve, colors.ink, 2, { lift: 3 });
    if (scene.value === "lens") return;
    for (const d of formula()) for (const side of [1, -1]) if (d < HALF[1]) view.dot(at(x, H / 2 + side * d), 5, colors.s2, { lift: 4 });
  }

  function drawSlab() {
    const angle = (sliders.angle.value * Math.PI) / 180;
    const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
    const along = (s) => at(EDGE - s * sin, H / 2 + s * cos);
    const [a, b] = [along(-400), along(400)];
    const far = (p) => [p[0] + 800, p[1], 0];
    view.polygon([a, far(a), far(b), b], { fill: fade(colors.s3, 0.12), stroke: colors.ink, width: 1.5, lift: 1 });
    // The dashed line stands on the edge. Both angles are measured from it.
    view.line(at(EDGE - 70 * cos, H / 2 - 70 * sin), at(EDGE + 100 * cos, H / 2 + 100 * sin), colors.ink, 1.5, { dash: [4, 4], lift: 2 });
    view.arrow(at(EDGE - 70, H / 2), [70, 0, 0], colors.s3, 4, 3);
    const behind = (snellAngle(sliders.angle.value, 1, sliders.slow.value) * Math.PI) / 180;
    if (Number.isFinite(behind)) view.arrow(at(EDGE, H / 2), [90 * Math.cos(angle - behind), -90 * Math.sin(angle - behind), 0], colors.s2, 4, 3);
  }

  function drawLens() {
    const [x, radius, thickness] = LENS;
    const shift = radius - thickness / 2;
    const half = Math.acos(shift / radius);
    const arc = (side) => Array.from({ length: 25 }, (_, i) => {
      const t = half * (1 - i / 12);
      return at(x + side * (radius * Math.cos(t) - shift), H / 2 - side * radius * Math.sin(t));
    });
    view.polygon([...arc(1), ...arc(-1)], { fill: fade(colors.s3, 0.15), stroke: colors.ink, width: 1.5, lift: 1 });
  }

  arrange();
  return {
    redraw() {
      table = blueToRed();
      dirty = true;
    },
    frame(dt) {
      wait = Math.min(6, wait + dt * PACE);
      const steps = Math.floor(wait);
      wait -= steps;
      if (steps) {
        // The film is slower than real water, and the source must be as slow.
        tank.advance(steps, scene.value === "moving" ? sliders.drift.value : 0);
        since += steps;
        if (scene.value === "moving" && tank.sources()[0] > W - BEACH) build();
        if (Math.floor(since / 20) !== Math.floor((since - steps) / 20)) report();
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}

/** Gives the names of a scene to its numbers. With `only`, leaves out what this scene does not have. */
function prefix(scene, entries, only = entries) {
  return Object.fromEntries(Object.entries(entries).filter(([name]) => name in only).map(([name, v]) => [`${scene}-${name}`, v]));
}
