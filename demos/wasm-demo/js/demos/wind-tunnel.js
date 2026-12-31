// A wind tunnel with any shape in it: what the air does, how hard it pushes, and how often vortices leave.

import { View, colors, fade } from "../view.js";
import { Stopwatch, caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { blueToRed, lines as unpack, strokePath, table } from "../fields.js";
import { Pixels } from "../pixels.js";
import { Plot } from "../plot.js";

const [COLUMNS, ROWS, PIPES] = [320, 128, 21];
/** Thickness of the shapes in cells, and the place of their middle. */
const SIZE = 16;
const MIDDLE = [86, ROWS / 2];
const REYNOLDS = [10, 20, 40, 60, 80, 100, 120, 150, 200, 300, 500, 1000];
/** Steps for a picture, and milliseconds that they may take. */
const [STEPS, MOST] = [6, 11];
/** What the plots show: this much time, in units of the time in which the wind moves by the size of the shape. */
const PAST = 60;
/** Viscosity of air in m²/s, divided by its density, and the wire of the example in meters. */
const [AIR, WIRE] = [1.5e-5, 1e-3];

const circle = Array.from({ length: 48 }, (_, i) => [0.5 * Math.cos((i * Math.PI) / 24), 0.5 * Math.sin((i * Math.PI) / 24)]);
/** The wing 2412 of the NACA: the camber line and the thickness at each place from the front to the back. */
function wing(long) {
  const [camber, place, thick] = [0.02, 0.4, 0.12];
  const at = (x, sign) => {
    const half = 5 * thick * (0.2969 * Math.sqrt(x) - 0.126 * x - 0.3516 * x ** 2 + 0.2843 * x ** 3 - 0.1036 * x ** 4);
    const line = x < place ? (camber / place ** 2) * (2 * place * x - x * x) : (camber / (1 - place) ** 2) * (1 - 2 * place + 2 * place * x - x * x);
    return [long * (x - 0.4), long * (line + sign * half)];
  };
  const along = Array.from({ length: 25 }, (_, i) => 0.5 - 0.5 * Math.cos((Math.PI * i) / 24));
  return [...along.map((x) => at(x, 1)), ...along.slice(1, -1).reverse().map((x) => at(x, -1))];
}
/** Round in front and pointed behind. */
const drop = [...Array.from({ length: 25 }, (_, i) => {
  const angle = Math.PI / 2 - 0.25 + ((Math.PI + 0.5) * i) / 24;
  return [0.5 * Math.cos(angle), 0.5 * Math.sin(angle)];
}), [1.9, 0]];
const SHAPES = {
  rod: { name: "Rod", outline: circle },
  square: { name: "Square", outline: [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] },
  plate: { name: "Plate", outline: [[-0.08, -0.5], [0.08, -0.5], [0.08, 0.5], [-0.08, 0.5]] },
  drop: { name: "Drop", outline: drop },
  wing: { name: "Wing", outline: wing(3), long: 3, turn: 8 },
};
const two = (v) => v.toFixed(2).replace("-", "−");

export function mount(root, { WindTunnel, measuredBeat }) {
  const pick = choice(root, "Shape", Object.entries(SHAPES).map(([id, { name }]) => [id, name]), "rod", (id) => {
    drawn = null;
    turn.value = SHAPES[id].turn ?? 0;
    middle = [...MIDDLE];
    place();
    lab.restart();
    forget();
  });
  const canvas = stage(root, "Air flows from left to right around a shape. Drag the shape to turn it, or draw a new one next to it.", "paint");
  canvas.style.aspectRatio = `${COLUMNS} / ${ROWS}`;
  canvas.style.height = "auto";
  legend(root, [["s2", "Drag"], ["s1", "Lift"]]);
  const say = caption(root);
  const bar = controls(root);
  const reynolds = bar.slider("Reynolds number", { min: 0, max: REYNOLDS.length - 1, value: 5, format: (i) => String(REYNOLDS[i]) }, () => place());
  const turn = bar.slider("Turn", { min: -90, max: 90, value: 0, format: (v) => `${v}°` }, () => place());
  const show = bar.select("Colors", [["swirl", "Swirl"], ["pressure", "Pressure"], ["speed", "Speed"]], "swirl", () => (hint = 0));
  const method = bar.select("Speeds come from", [["four", "Four cells"], ["one", "One cell"]], "four", () => {
    lab.setSimple(method.value === "one");
    forget();
  });
  const smokes = bar.toggle("Smoke", true);
  const along = bar.toggle("Streamlines", false);
  bar.button("Start again", () => {
    lab.restart();
    forget();
  });
  const numbers = readouts(root, { drag: "Drag coefficient", lift: "Lift coefficient", beat: "Strouhal number", known: "Measured for a rod", wire: "A wire of 1 mm in such a wind", time: "Computing time for a picture" });
  const pair = h("div", { class: "pair" });
  const [one, other] = [h("div", {}, h("h3", {}, "Drag and lift")), h("div", {}, h("h3", {}, "How often vortices leave"))];
  pair.append(one, other);
  root.append(pair);
  const forces = new View(stage(one, "The coefficients of drag and lift over time", "low"), { flat: true });
  legend(one, [["s2", "Drag"], ["s1", "Lift"]]);
  const beats = new View(stage(other, "The Strouhal number for each Reynolds number: measured as a line, and computed here as dots", "low"), { flat: true });
  legend(other, [["muted", "Measured for a rod"], ["s1", "Computed here"]]);

  const view = new View(canvas, { flat: true, target: [COLUMNS / 2, ROWS / 2, 0], fit: [COLUMNS / 2, ROWS / 2] });
  const lab = new WindTunnel(COLUMNS, ROWS, PIPES);
  const pixels = new Pixels(COLUMNS, ROWS);
  const watch = new Stopwatch();
  let [drawn, middle, outline, size] = [null, [...MIDDLE], [], SIZE];
  /** The line that is being drawn, and the angle between the pointer and the shape while it is turned. */
  let [sketch, held] = [null, null];
  let past = [];
  /** When the wind met this shape. Its first push is far larger than all that follows. */
  let since = null;
  let found = new Map();
  let steps = STEPS;
  let hint = 0;

  function forget() {
    past = [];
    since = null;
    root.dataset.wind = "0";
  }

  /** Puts the shape into the tunnel with its size and direction. */
  function place() {
    const angle = (-turn.value * Math.PI) / 180;
    const [c, s] = [Math.cos(angle), Math.sin(angle)];
    const points = drawn ?? SHAPES[pick.value].outline.map((p) => p.map((v) => v * SIZE));
    outline = points.map(([x, y]) => [middle[0] + c * x - s * y, middle[1] + s * x + c * y]);
    const heights = outline.map((p) => p[1]);
    // Wings are compared by their length, and other shapes by their thickness across the wind.
    const { long } = SHAPES[pick.value];
    size = Math.max(4, long && !drawn ? long * SIZE : Math.max(...heights) - Math.min(...heights));
    lab.setShape(Float32Array.from(outline.flat()), size, REYNOLDS[reynolds.value]);
    forget();
  }

  const inside = ([x, y]) => outline.reduce((is, [ax, ay], i) => {
    const [bx, by] = outline[(i + 1) % outline.length];
    return ay > y !== by > y && x < ax + ((y - ay) * (bx - ax)) / (by - ay) ? !is : is;
  }, false);
  const near = (p) => inside(p) || outline.some(([x, y]) => Math.hypot(x - p[0], y - p[1]) < 5);
  const angleOf = ([x, y]) => (Math.atan2(y - middle[1], x - middle[0]) * 180) / Math.PI;

  canvas.addEventListener("pointerdown", (e) => {
    const p = view.unproject(e).slice(0, 2);
    if (near(p)) held = angleOf(p) + turn.value;
    else sketch = [p];
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    const p = view.unproject(e).slice(0, 2);
    canvas.style.cursor = held !== null ? "grabbing" : near(p) && !sketch ? "grab" : "crosshair";
    if (held !== null) {
      const angle = ((held - angleOf(p) + 540) % 360) - 180;
      turn.value = Math.round(Math.max(-90, Math.min(90, angle)));
      place();
    } else if (sketch && Math.hypot(p[0] - sketch.at(-1)[0], p[1] - sketch.at(-1)[1]) > 1.2) {
      sketch.push(p.map((v, k) => Math.max(4, Math.min([COLUMNS - 60, ROWS - 4][k], v))));
    }
  });
  const stop = () => {
    held = null;
    const line = sketch;
    sketch = null;
    if (!line || line.length < 6) return;
    const area = line.reduce((sum, [x, y], i) => {
      const [u, v] = line[(i + 1) % line.length];
      return sum + (x * v - u * y) / 2;
    }, 0);
    if (Math.abs(area) < 25) return;
    middle = [0, 1].map((k) => line.reduce((sum, p) => sum + p[k], 0) / line.length);
    drawn = line.map((p) => [p[0] - middle[0], p[1] - middle[1]]);
    turn.value = 0;
    place();
  };
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);

  function paint() {
    const kind = show.value;
    const values = kind === "swirl" ? lab.swirls() : kind === "pressure" ? lab.pressures() : lab.speeds();
    const bytes = kind === "speed" ? table(colors["seq-0"], colors.s1, colors["seq-1"]) : blueToRed();
    const [scale, shift] = { swirl: [(127 * SIZE) / 5, 127.5], pressure: [150, 127.5], speed: [255 / 1.7, 0] }[kind];
    const { data } = pixels.image;
    for (let row = 0; row < ROWS; row++) {
      // The first row of an image is on top, and the first row of the air at the bottom.
      let to = 4 * (ROWS - 1 - row) * COLUMNS;
      for (let k = row * COLUMNS; k < (row + 1) * COLUMNS; k++, to += 4) {
        const at = 3 * Math.max(0, Math.min(255, Math.round(scale * values[k] + shift)));
        data[to] = bytes[at];
        data[to + 1] = bytes[at + 1];
        data[to + 2] = bytes[at + 2];
      }
    }
    pixels.context.putImageData(pixels.image, 0, 0);
    view.push(-1, (c) => pixels.draw(c, 0, 0, view.width, view.height, { smooth: true }));
  }

  /** Smoke lines, cut where the wind has pulled them too far apart. */
  function drawSmoke() {
    const color = fade(colors.ink, 0.62);
    view.push(1, (c) => {
      c.beginPath();
      for (const line of unpack(lab.smoke())) {
        line.forEach(([x, y], i) => {
          const [a, b] = view.project([x, y, 0]);
          const far = i && Math.hypot(x - line[i - 1][0], y - line[i - 1][1]) > 7;
          i && !far ? c.lineTo(a, b) : c.moveTo(a, b);
        });
      }
      c.strokeStyle = color;
      c.lineWidth = Math.max(1, view.width / 620);
      c.lineJoin = "round";
      c.stroke();
    });
  }

  function drawShape(drag, lift) {
    view.polygon(outline.map((p) => [...p, 0]), { fill: colors.shape, stroke: colors.ink, width: 1.5, lift: 3 });
    const at = [...middle, 0];
    const long = 14;
    if (Math.abs(drag) > 0.02) view.arrow(at, [long * drag, 0, 0], colors.s2, 4, 4);
    if (Math.abs(lift) > 0.02) view.arrow(at, [0, long * lift, 0], colors.s1, 4, 4);
    if (sketch) strokePath(view, sketch, colors.ink, 2.5, { lift: 5 });
  }

  function drawPlots(rod) {
    forces.clear();
    const now = past.at(-1)?.[0] ?? 0;
    const values = past.flatMap((p) => [p[1], p[2]]);
    const [low, high] = [Math.min(-0.5, ...values) - 0.1, Math.max(1.6, ...values) + 0.1];
    let plot = new Plot(forces, { x: [-PAST, 0], y: [Math.max(-3, low), Math.min(4, high)], box: [40, 14, -12, -36] });
    plot.axes({ x: "Way of the wind, in sizes of the shape", formatX: (v) => String(Math.abs(v)) });
    plot.clip(() => {
      plot.line([[-PAST, 0], [0, 0]], colors.muted, 1);
      [[1, "s2"], [2, "s1"]].forEach(([k, color]) => plot.line(past.map((p) => [p[0] - now, p[k]]), colors[color], 2));
    });

    beats.clear();
    plot = new Plot(beats, { x: [0, 320], y: [0, 0.3], box: [44, 14, -12, -36] });
    plot.axes({ x: "Reynolds number", ys: [0, 0.1, 0.2, 0.3], xs: [0, 49, 100, 200, 300] });
    plot.line(Array.from({ length: 27 }, (_, i) => 50 + 5 * i).map((x) => [x, measuredBeat(x)]), colors.muted, 2.5);
    plot.stroke([[plot.px(49), plot.top], [plot.px(49), plot.bottom]], colors.line, 1.5, [4, 4]);
    plot.label(plot.px(24.5), plot.py(0.27), "calm", { align: "center", color: colors.muted, light: true });
    plot.clip(() => {
      for (const [x, y] of found) plot.dot([x, y], x === REYNOLDS[reynolds.value] && rod ? 6 : 4, colors.s1);
    });
  }

  function explain(drag, lift, beat) {
    if (sketch) return "Close the line, and the wind has to go around it.";
    if (method.value === "one") return "Now the air only takes its speed from the one cell where it comes from. This is simple and never fails, but it blurs, as if there was honey in the air. The vortices are weaker, and the lift swings about half as far.";
    const number = REYNOLDS[reynolds.value];
    const known = !drawn && pick.value;
    if (hint > 9 && !drawn && known === "rod" && number === 100) return "Now draw a shape of your own into the wind, or drag this one to turn it.";
    if (beat) return "Vortices leave in turn, above and below. Each one takes a bit of momentum with it, so the shape gets pushed up and down. This row of vortices is called a vortex street.";
    if (known === "wing") return turn.value > 16 ? "Too steep. The air cannot follow the upper side any more, and large vortices leave. Pilots call this a stall." : "The wing turns the air down, so the air pushes the wing up. In the colors of the pressure you see that the pull on the upper side does most of it.";
    if (number < 47) return "The wind is weak compared to the friction in the air. Two whirls hide behind the shape, and nothing moves any more.";
    return "The air runs into the shape, goes around it, and leaves a slow wake behind. It takes some time until it starts to swing.";
  }

  function draw() {
    const [drag, lift] = lab.force();
    const beat = lab.beat();
    const rod = !drawn && pick.value === "rod";
    const number = REYNOLDS[reynolds.value];
    if (rod && beat && method.value === "four") found.set(number, beat);
    view.clear();
    paint();
    if (along.checked) for (const line of unpack(lab.streamlines(26))) strokePath(view, line, fade(colors.ink, 0.5), 1.2, { lift: 1 });
    if (smokes.checked) drawSmoke();
    drawShape(drag, lift);
    view.flush();
    drawPlots(rod);
    const speed = (number * AIR) / WIRE;
    numbers.set({
      drag: two(drag), lift: two(lift), beat: beat ? beat.toFixed(3) : "–",
      known: rod && number >= 49 && number <= 180 ? measuredBeat(number).toFixed(3) : "–",
      wire: beat ? `${speed.toFixed(1)} m/s, hums at ${Math.round((beat * speed) / WIRE)} Hz` : `${speed.toFixed(1)} m/s`,
    });
    say(explain(drag, lift, beat));
  }

  place();
  draw();
  return {
    redraw: draw,
    frame(dt) {
      hint += dt;
      const took = watch.run(() => lab.advance(steps));
      if (watch.value > MOST && steps > 1) steps -= 1;
      else if (watch.value < 0.6 * MOST && steps < STEPS) steps += 1;
      const time = lab.time() / size;
      since ??= time;
      root.dataset.wind = Math.floor(time - since);
      if (time - since > 1.5) past.push([time, ...lab.force()]);
      past = past.filter((p) => time - p[0] < PAST);
      draw();
      numbers.set({ time: `${watch.value.toFixed(1)} ms for ${steps} steps` });
      return took;
    },
  };
}
