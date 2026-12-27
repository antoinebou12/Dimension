// A pattern grows line by line. Left: the picture. Right: the place in the stamp that one pixel looks up.

import { colors, fade } from "../view.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, digits, h, player, readouts } from "../ui.js";
import { box, letters, pointer, sheet, stroke } from "../flat.js";

const PATTERNS = [
  ["tiles", "Tiles"], ["bricks", "Bricks"], ["mirrors", "Mirrors"], ["turned", "Turned tiles"],
  ["ring", "Ring"], ["kaleidoscope", "Kaleidoscope"], ["twist", "Twist"], ["waves", "Waves"],
];
const [WIDTH, HEIGHT] = [288, 192];
const STAMP = 96;

export function mount(root, { PixelShader, patternLines, patternShader }) {
  let [dirty, lines, shaders, marked, time] = [true, [], [], [200, 130], 0];
  const pick = choice(root, "Pattern", PATTERNS, "tiles", () => {
    steps.restart();
    load();
  });
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div", {}, h("h3", {}, "The picture")), h("div", {}, h("h3", {}, "Where the marked pixel looks"))];
  pair.append(left, right);
  const view = sheet(left, "The picture after the marked line, with a marked pixel", "photo");
  const map = sheet(right, "The stamp in the middle of the plane, and the way of the marked pixel");
  for (const v of [view, map]) {
    v.canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
    v.canvas.style.height = "auto";
  }
  const program = h("ol", { class: "code-steps code-text", "aria-label": "The lines of the pattern, with the last one marked that has run" });
  root.append(program);
  const say = caption(root);
  const steps = player(root, { label: "Line", interval: 1.8, onChange: () => (dirty = true) });
  const numbers = readouts(root, { from: "Marked pixel", to: "It looks up", work: "Operations for each pixel" });
  const bar = controls(root);
  const stamp = bar.select("Stamp", [["letter", "Letter F"], ["arcs", "Two arcs"], ["eye", "Circles"]], "letter", () => load());
  const amount = bar.slider("How many", { min: 1, max: 8, step: 0.5, value: 4, format: (v) => v.toFixed(1) }, () => load());
  const pixels = new Pixels(WIDTH, HEIGHT);
  const sample = new Pixels(STAMP, STAMP);

  function load() {
    for (const s of shaders) s.free();
    const words = patternLines(pick.value, amount.value);
    lines = words.filter((_, i) => i % 2 === 0).map((line, i) => [line, words[2 * i + 1]]);
    shaders = Array.from({ length: lines.length + 1 }, (_, n) => new PixelShader(patternShader(pick.value, stamp.value, amount.value, n), WIDTH, HEIGHT));
    // The stamp alone, on a square with the side 1.
    const alone = new PixelShader(patternShader(pick.value, stamp.value, amount.value, 0), STAMP, STAMP);
    sample.rgba(alone.paint());
    alone.free();
    program.replaceChildren(h("li", {}, "vec2 p = (gl_FragCoord.xy - 0.5 * u_resolution) / u_resolution.y;"), ...lines.map(([line]) => h("li", {}, line)));
    steps.setMax(lines.length);
    dirty = true;
  }

  /** The line of the shader after the first `n` lines of the pattern. */
  const placeLine = (n) => patternShader(pick.value, stamp.value, amount.value, n).split("\n").findIndex((l) => l.includes("vec2 place = p;")) + 1;

  /** Where the marked pixel looks after `n` lines. */
  function lookup(n) {
    const trace = shaders[n].trace(...marked);
    const at = trace.lines.lastIndexOf(placeLine(n));
    const place = [trace.values[4 * at], trace.values[4 * at + 1]];
    trace.free();
    return place;
  }

  view.canvas.addEventListener("pointerdown", (event) => {
    mark(event);
    view.canvas.setPointerCapture(event.pointerId);
  });
  view.canvas.addEventListener("pointermove", (event) => event.buttons && mark(event));
  function mark(event) {
    const [x, y] = pointer(view, event);
    marked = [
      Math.min(WIDTH - 1, Math.max(0, Math.floor((x / view.width) * WIDTH))),
      Math.min(HEIGHT - 1, Math.max(0, Math.floor((1 - y / view.height) * HEIGHT))),
    ];
    dirty = true;
  }

  function draw() {
    const n = Math.min(steps.step, lines.length);
    for (const s of shaders) s.set(time, 0, 0);
    pixels.rgba(shaders[n].paint());
    view.clear();
    pixels.draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    const [w, hh] = [view.width / WIDTH, view.height / HEIGHT];
    const at = [(marked[0] + 0.5) * w, view.height - (marked[1] + 0.5) * hh];
    for (const [color, width] of [["#fff", 5], [colors.high, 2.5]]) {
      view.context.beginPath();
      view.context.arc(...at, 7, 0, 7);
      view.context.strokeStyle = color;
      view.context.lineWidth = width;
      view.context.stroke();
    }

    const way = Array.from({ length: n + 1 }, (_, i) => lookup(i));
    const far = Math.max(1.1, ...way.flatMap(([x, y]) => [Math.abs(x) / 1.35, Math.abs(y)])) * 1.12;
    map.clear();
    const c = map.context;
    const k = map.height / (2 * far);
    const spot = ([x, y]) => [map.width / 2 + x * k, map.height / 2 - y * k];
    stroke(c, [spot([-99, 0]), spot([99, 0])], colors.line, 1);
    stroke(c, [spot([0, -99]), spot([0, 99])], colors.line, 1);
    sample.draw(c, ...spot([-0.5, 0.5]), k, k, { smooth: true });
    const [bx, by] = spot([-0.5, 0.5]);
    box(c, bx, by, k, k, { stroke: colors.muted, line: 1.5, radius: 0 });
    letters(c, "stamp, from −0.5 to 0.5", map.width / 2, by + k + 12, { color: colors.muted, size: 12, weight: 400 });
    way.forEach((p, i) => {
      if (i) {
        const [a, b] = [spot(way[i - 1]), spot(p)];
        if (Math.hypot(b[0] - a[0], b[1] - a[1]) > 4) stroke(c, [a, b], fade(colors.high, 0.55), 1.5, { arrow: true });
      }
      const last = i === n;
      c.beginPath();
      c.arc(...spot(p), last ? 7 : 3.5, 0, 7);
      c.fillStyle = last ? colors.high : fade(colors.high, 0.6);
      c.fill();
      if (last) {
        c.strokeStyle = "#fff";
        c.lineWidth = 2;
        c.stroke();
      }
    });
    [...program.children].forEach((li, i) => li.classList.toggle("on", i === n));
    say(n ? lines[n - 1][1] : "Each pixel begins with its own place, with zero in the middle of the picture. The stamp is one unit wide, so it appears once.");
    const show = ([x, y]) => `${digits(x, 2)}, ${digits(y, 2)}`;
    numbers.set({ from: show(way[0]), to: show(way[n]), work: shaders[n].work });
  }

  load();
  return {
    frame(dt) {
      steps.tick(dt);
      const moves = steps.step && lines.slice(0, steps.step).some(([line]) => line.includes("u_time"));
      if (moves) time += Math.min(dt, 0.1);
      if (dirty || moves || view.dirty || map.dirty) draw();
      dirty = view.dirty = map.dirty = false;
    },
    redraw: () => (dirty = true),
  };
}
