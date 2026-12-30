/**
 * f32 and f64: the bits of a number, the memory of a matrix, the measured speed, and places where
 * f32 fails or is good enough. All numbers are computed by the library (`mathlib/src/precision.rs`,
 * `mathlib/src/summation.rs`).
 */
import { initLib, byId, showError, needRebuild } from "../shared.js";
import { bars, chart, controls, digits, dot, el, figure, label, line, memory, whenSeen } from "../figure.js";
import { Bench } from "../timing.js";

const SINGLE = 2; // color of f32
const DOUBLE = 1; // color of f64
const FIXED = 3; // color of f32 with a remedy

/** Meters in a fitting unit. */
function meters(x) {
  const size = Math.abs(x);
  if (!size) return "0 m";
  if (size >= 1000) return `${digits(x / 1000)} km`;
  if (size >= 1) return `${digits(x)} m`;
  if (size >= 1e-3) return `${digits(x * 1e3)} mm`;
  if (size >= 1e-6) return `${digits(x * 1e6)} µm`;
  return `${digits(x)} m`;
}

/** The bits of a number in both types. */
function bits(host, lib) {
  host.append(
    el("h3", {}, "A number in bits"),
    el("p", {}, "Both types store a sign, an exponent and a fraction, like 1.101 · 2⁵ with binary digits. The exponent sets the size, the fraction the precision. Neighboring numbers have a gap between them, and it grows with the number."));
  const bar = controls(host);
  const samples = [["0.1", "0.1"], ["16777217", "16 777 217"], ["3.141592653589793", "π"], ["1e-20", "10⁻²⁰"]];
  const pick = bar.choice("Number", samples, "0.1", (value) => {
    input.value = value;
    show();
  });
  const input = bar.text("or", "0.1", show, { size: 18 });
  const out = el("div", { id: "precision-bits" });
  host.append(out);

  function show() {
    const x = Number(input.value.replace(",", "."));
    const valid = input.value.trim() !== "" && Number.isFinite(x);
    input.setAttribute("aria-invalid", String(!valid));
    if (!valid) return;
    pick.set(input.value);
    out.replaceChildren(...[[false, "f32", 8], [true, "f64", 11]].map(([double, name, exponent]) => {
      const text = lib.numberBits(x, double);
      const [stored, gap] = lib.storedNumber(x, double);
      const color = (i) => (i === 0 ? 4 : i <= exponent ? 3 : 1);
      return el("div", {},
        el("p", { class: "lab-note" }, el("b", {}, name), ` stores ${written(stored)}. The next number is ${digits(gap, 2)} further.`),
        el("div", { class: "lab-bits", role: "img", "aria-label": `${name}: ${text}` },
          ...[...text].map((bit, i) => el("span", { class: bit === "1" ? "" : "zero", style: `--key: var(--c${color(i)})` }, bit))));
    }), keys());
  }
  const keys = () => el("ul", { class: "lab-legend" }, ...[["sign", 4], ["exponent", 3], ["fraction", 1]].map(([name, color]) =>
    el("li", {}, el("i", { style: `--key: var(--c${color})` }), name)));
  // More digits than f64 keeps, so that its error shows as well.
  const written = (x) => {
    const [front, exponent] = x.toExponential(20).split("e");
    if (x === 0 || (Math.abs(x) >= 1e-6 && Math.abs(x) < 1e15)) return x.toPrecision(21).replace(/\.?0+$/, "") || "0";
    return `${front.replace(/\.?0+$/, "")} · 10^${Number(exponent)}`;
  };
  show();
}

/** Bytes of a matrix, and the measured speed. */
function storageAndSpeed(host) {
  host.append(el("h3", {}, "Half the memory"));
  const bar = controls(host);
  const size = bar.slider("Matrix", { min: 100, max: 10000, step: 100, value: 4000, format: (v) => `${v} × ${v}` }, bytes);
  const show = bars(host, { label: "Memory of the matrix", id: "precision-bytes", format: memory });
  function bytes() {
    const n = size.value;
    show([{ name: "f64, 8 bytes each", value: 8 * n * n, color: DOUBLE }, { name: "f32, 4 bytes each", value: 4 * n * n, color: SINGLE }]);
  }
  bytes();

  host.append(
    el("h3", {}, "Is it faster?"),
    el("p", {}, "One by one, both types take the same time: the processor adds two f32 as quickly as two f64. The gain comes from doing several at once (", el("dfn", {}, "SIMD"),
      "): a register with 128 bits holds four f32, but only two f64. And if the numbers have to come from main memory, half the bytes arrive in half the time. Both are measured here, on your computer."));
  const choice = controls(host);
  const lengths = { short: 4000, long: 4000000 };
  const length = choice.choice("Lists with", [["short", "4 thousand numbers"], ["long", "4 million numbers"]], "short", run);
  const again = choice.button("Measure again", run, { id: "precision-run", icon: "again" });
  const plot = bars(host, { label: "Time per number, for f32 and f64", id: "precision-speed", format: (v) => `${digits(v)} ns` });
  const note = el("p", { class: "lab-note", id: "out-precision-bench", "aria-live": "polite" });
  host.append(note, el("p", { class: "lab-note quiet" },
    "Time per number, or per multiplication in the matrix product (256 × 256). Median of up to 15 rounds after a warm-up; the small numbers show the middle half of the rounds."));

  const bench = new Bench(note);
  async function run() {
    again.disabled = true;
    const n = lengths[length.value];
    const work = [
      ["sum, one by one", (double) => ["sum", n, "naive", double]],
      ["sum, SIMD", (double) => ["sum", n, "lanes", double]],
      ["sum, Kahan", (double) => ["sum", n, "kahan", double]],
      ["dot product, one by one", (double) => ["dot", n, false, double]],
      ["dot product, SIMD", (double) => ["dot", n, true, double]],
      ["matrix product, one by one", (double) => ["product", 256, "ijk", double]],
      ["matrix product, SIMD", (double) => ["product", 256, "blocked", double]],
    ];
    const rows = work.flatMap(([name]) => [
      { name: `${name}, f64`, color: DOUBLE, value: NaN, empty: "…" },
      { name: `${name}, f32`, color: SINGLE, value: NaN, empty: "…" },
    ]);
    plot(rows);
    note.textContent = "Measuring …";
    try {
      const done = await bench.measure(work.flatMap(([, job]) => [job(true), job(false)]), (index, result) => {
        const kind = Math.floor(index / 2);
        const count = kind < 3 ? n : kind < 5 ? n : 256 ** 3;
        const each = 1e6 / count;
        rows[index].value = result.median * each;
        rows[index].note = `(${digits(result.low * each)} to ${digits(result.high * each)})`;
        plot(rows);
        note.textContent = `Measured ${index + 1} of ${rows.length} …`;
      });
      if (!done) return;
      const gain = (kind) => (rows[2 * kind].value / rows[2 * kind + 1].value).toFixed(1);
      note.textContent = `f64 takes ${gain(0)} times as long as f32 for a sum one by one. With SIMD, it takes ${gain(1)} times as long for the sum, ${gain(4)} times for the dot product and ${gain(6)} times for the matrix product.`;
    } catch (error) {
      note.textContent = `Could not measure: ${error.message}`;
    }
    again.disabled = false;
  }
  whenSeen(host.closest("section"), run);
}

/** A wheel far away from the origin of the world. */
function farAway(host, lib) {
  host.append(
    el("p", {}, "A wheel of 30 cm rolls through a large game world. Each point of its rim is stored as a position in the world, in meters. Far away from the origin, the gap between two f32 numbers is wider than the detail of the wheel."));
  const bar = controls(host);
  const stops = [["10", "10 m"], ["100000", "100 km"], ["1000000", "1000 km"], ["5000000", "5000 km"]];
  const pick = bar.choice("Distance", stops, "1000000", (value) => {
    slider.set(Number(value));
    fig.redraw();
    tell();
  });
  const slider = bar.slider("", { min: 1, max: 1e7, value: 1e6, log: true, format: meters }, (value) => {
    pick.set(String(value));
    fig.redraw();
    tell();
  });
  let turn = 0;
  const radius = 0.3;
  const points = 48;

  function draw(ctx, width, height, c) {
    const wide = width > 520;
    const size = Math.min(wide ? width / 2 : width, height / (wide ? 1 : 2)) - 34;
    [[false, "f32", SINGLE], [true, "f64", DOUBLE]].forEach(([double, name, color], k) => {
      const cx = wide ? width * (0.25 + 0.5 * k) : width / 2;
      const cy = wide ? height / 2 + 8 : height * (0.25 + 0.5 * k) + 8;
      const scale = size / 2 / (radius * 1.25);
      const flat = lib.wheelRim(slider.value, radius, turn, points, double);
      const at = (i) => [cx + scale * flat[2 * i], cy - scale * flat[2 * i + 1]];
      ctx.save();
      ctx.beginPath();
      ctx.rect(wide ? (k * width) / 2 : 0, wide ? 0 : (k * height) / 2, wide ? width / 2 : width, wide ? height : height / 2);
      ctx.clip();
      ctx.beginPath();
      ctx.arc(cx, cy, scale * radius, 0, 2 * Math.PI);
      ctx.strokeStyle = c.border;
      ctx.lineWidth = 8;
      ctx.stroke();
      const rim = Array.from({ length: points + 1 }, (_, i) => at(i % points));
      line(ctx, rim, c.s[color - 1], 2.5);
      for (let i = 0; i < points; i += 6) line(ctx, [[cx, cy], at(i)], c.s[color - 1], 1.5);
      rim.forEach(([x, y]) => dot(ctx, x, y, c.s[color - 1], 3));
      ctx.restore();
      label(ctx, name, wide ? (k * width) / 2 + 14 : 14, (wide ? 0 : (k * height) / 2) + 18, c, { bold: true, size: 15 });
    });
  }
  const fig = figure(host, {
    label: "A rolling wheel far from the origin: with f32 its points jump to a coarse grid, with f64 it stays round",
    id: "canvas-precision",
    height: (width) => (width > 520 ? 300 : 520),
    caption: "The wide gray ring is the true shape.",
    draw,
  });
  const note = el("p", { class: "lab-note", id: "precision-far" });
  host.append(note);
  function tell() {
    const distance = slider.value;
    const [, gap] = lib.storedNumber(distance, false);
    const [, fine] = lib.storedNumber(distance, true);
    note.textContent = `${meters(distance)} from the origin, two neighboring f32 numbers are ${meters(gap)} apart, two f64 numbers ${meters(fine)}. ` +
      (gap < 1e-4 ? "That is less than a tenth of a millimeter, so f32 is good enough here."
        : gap < 2e-3 ? "The wheel still looks round, but it trembles when it rolls slowly."
          : "The wheel falls apart. Games therefore move the origin along with the player.");
  }
  tell();

  // Turns while it is in view.
  let last = 0;
  let visible = false;
  new IntersectionObserver(([entry]) => {
    const start = entry.isIntersecting && !visible;
    visible = entry.isIntersecting;
    if (start && !matchMedia("(prefers-reduced-motion: reduce)").matches) requestAnimationFrame(tick);
  }).observe(fig.canvas);
  function tick(now) {
    if (!visible) return;
    turn += Math.min(0.05, (now - last) / 1000) * 0.5;
    last = now;
    fig.redraw();
    requestAnimationFrame(tick);
  }
}

/** A clock that adds the length of a frame again and again. */
function clock(host, lib) {
  host.append(
    el("p", {}, "A program draws 60 pictures per second and adds 1/60 s to its clock each time. The larger the sum gets, the more digits of the small number are cut off. ",
      el("dfn", {}, "Kahan summation"), " keeps the part that was cut off in a second number and adds it to the next frame. It is still f32."));
  const plot = chart(host, {
    label: "Error of the clock over the running time",
    id: "precision-clock",
    height: 260,
    x: { label: "hours since the start", range: [0, 160], format: (v) => digits(v, 4) },
    y: { label: "error of the clock", ticks: [-20, -10, -5, 0, 5, 10, 20, 30].map((h) => h * 3600), format: (v) => `${digits(v / 3600)} h`, space: 52 },
  });
  const note = el("p", { class: "lab-note", id: "out-precision-err", "aria-live": "polite" });
  host.append(note);
  const wrong = (s) => (s < 60 ? `${digits(s)} s` : s < 3600 ? `${digits(s / 60)} minutes` : `${digits(s / 3600)} hours`);
  const rate = 60;
  const chunk = 3600 * rate; // one hour
  function run() {
    const clocks = new lib.FrameClock(rate);
    const lines = [
      { name: "f32", color: SINGLE, points: [[0, 0]] },
      { name: "Kahan f32", color: FIXED, points: [[0, 0]] },
    ];
    const step = () => {
      const [right, single, kahan] = clocks.advance(chunk);
      const hours = right / 3600;
      lines[0].points.push([hours, single - right]);
      lines[1].points.push([hours, kahan - right]);
      plot.update(lines);
      note.textContent = `After ${digits(hours, 4)} hours: the f32 clock is wrong by ${wrong(Math.abs(single - right))}, with Kahan summation by ${digits(Math.abs(kahan - right))} s.`;
      if (hours < 160) requestAnimationFrame(step);
      else {
        clocks.free();
        note.textContent += " Once the clock shows 72.8 hours, 1/60 s is rounded up to 1/32 s, so it runs almost twice as fast. Once it shows 145.6 hours it stops: a frame is less than half of the gap to the next number.";
      }
    };
    step();
  }
  whenSeen(plot.wrap, run);
}

/** The difference of two numbers that are almost equal. */
function difference(host, lib) {
  host.append(
    el("p", {}, "The Earth is round, so the ground falls below a flat line of sight. For a way w and the radius R it falls by R · (1 − cos(w/R)). On a short way, the cosine is almost 1. The leading digits cancel out, and what is left is mostly rounding error. The same height is 2R · sin²(w/2R), a formula without a difference."));
  const plot = chart(host, {
    label: "How far the ground falls below a flat line, over the way",
    id: "precision-difference",
    height: 260,
    x: { label: "way", format: (v) => `${digits(v)} km` },
    y: { label: "drop of the ground", format: meters, space: 52 },
  });
  const steps = Array.from({ length: 101 }, (_, i) => 0.05 * i);
  const values = steps.map((way) => lib.earthDrop(1000 * way));
  plot.update([
    { name: "f32, difference", color: SINGLE, points: steps.map((way, i) => [way, values[i][0]]) },
    { name: "f64, difference", color: DOUBLE, points: steps.map((way, i) => [way, values[i][1]]) },
    { name: "f32, sin²", color: FIXED, points: steps.map((way, i) => [way, values[i][2]]), dash: true },
  ]);
  const [single, double] = lib.earthDrop(1000);
  host.append(el("p", { class: "lab-note" },
    `After 1 km the ground is ${meters(double)} lower. The difference in f32 says ${meters(single)}. The formula with sin² is right in f32 too, so a better formula can help more than more bits.`));
}

function failures(host, lib) {
  host.append(el("h3", {}, "Where f32 fails, and where it does not matter"));
  const bar = controls(host);
  const tabs = [
    ["far", "far from the origin", farAway],
    ["clock", "a long sum", clock],
    ["difference", "a small difference", difference],
  ];
  const places = Object.fromEntries(tabs.map(([key, , build]) => {
    const place = el("div", { hidden: true });
    let built = false;
    return [key, { place, open: () => built || (built = true, build(place, lib)) }];
  }));
  bar.choice("Example", tabs, "far", open);
  host.append(...Object.values(places).map(({ place }) => place));
  function open(key) {
    for (const [name, { place }] of Object.entries(places)) place.hidden = name !== key;
    places[key].open();
  }
  open("far");
}

try {
  const lib = await initLib();
  const host = byId("precision-lab-host");
  if (typeof lib.FrameClock !== "function") {
    host.textContent = needRebuild;
  } else {
    failures(host, lib);
    bits(host, lib);
    storageAndSpeed(host);
  }
} catch (error) {
  showError(error.message || String(error));
}
