// A throw through moving air. Slopes tell how to hit a target, or what the wind was.

import { lineChart } from "../chart.js";
import { groups } from "../fields.js";
import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";

/** The first throw, and the throw whose way somebody saw. */
const [FIRST, SEEN] = [[8, 6, 0], [12, 10, 0]];
/** The first guess for the air: no wind, and nearly no drag. */
const CALM = [0.01, 0, 0];
/** Somebody measures the ball after every fifth step, with this error in meters. */
const [EVERY, NOISE] = [5, 0.05];
const [TRIES, LUCKY, ROUNDS] = [60, 400, 5];
const PARTS = ["Forward", "Up", "Sideways"];
/** The flight on the screen is this much faster than in the world. */
const PACE = 1.6;
const signed = (v, n = 4) => digits(v, n).replace("-", "−");

export function mount(root, { throwPath, throwTick, throwSlope, throwSearch, throwSeen, throwFindAir }) {
  const task = choice(root, "Question", [["hit", "Hit the target"], ["wind", "Find the wind"]], "hit", () => load(true));
  const canvas = stage(root, "A ball flies over a field. Drag the target, or drag beside it to turn the picture.");
  legend(root, [["s1", "This throw"], ["muted", "Throws before"], ["s2", "Target, or places that somebody saw"], ["s3", "How the speed should change"]]);
  const steps = player(root, { label: "Throw", onChange: () => show(), interval: 1.3 });
  const say = caption(root);
  const bar = controls(root);
  const search = bar.select("The next throw comes from", [["tape", "The slope"], ["luck", "Luck"]], "tape", () => load(true));
  const change = () => load(false);
  const metersPerSecond = (v) => `${v} m/s`.replace("-", "−");
  const along = bar.slider("Wind along the throw", { min: -15, max: 15, value: -4, format: metersPerSecond }, change);
  const across = bar.slider("Wind from the side", { min: -15, max: 15, value: 6, format: metersPerSecond }, change);
  const drag = bar.slider("Drag", { min: 0, max: 0.3, step: 0.01, value: 0.05, format: (v) => `${v.toFixed(2)} per m` }, change);
  const far = bar.slider("Target, forward", { min: 2, max: 25, step: 0.5, value: 16, format: (v) => `${v} m` }, change);
  const side = bar.slider("Target, sideways", { min: -10, max: 10, step: 0.5, value: 4, format: (v) => `${v} m`.replace("-", "−") }, change);
  const row = h("div", { class: "pair" });
  root.append(row);
  const [left, right] = [h("div"), h("div")];
  row.append(left, right);
  const chart = lineChart(left, { title: "How far off, after each simulated throw", x: "Throws", y: "Meters", log: true, height: 230 });
  const table = h("table", { class: "compare" });
  right.append(h("div", { class: "scroll-x" }, table));
  const numbers = readouts(right, { off: "This throw is off by", throws: "Throws until here" });

  const view = new View(canvas, { target: [11, 1.4, 0], fit: [14.5, 6], yaw: 0.35, pitch: 0.5 });
  const tick = throwTick();
  const air = () => [drag.value, along.value, across.value];
  const target = () => [far.value, side.value];
  const way = (speed, wind) => groups(throwPath(new Float64Array(speed), new Float64Array(wind)), 3);
  let tries = [];
  let paths = [];
  let seen = [];
  let clock = 0;

  function load(fresh) {
    const hit = task.value === "hit";
    for (const [control, on] of [[search, hit], [far.input, hit], [side.input, hit]]) control.disabled = !on;
    if (hit) {
      const run = (method, most) => groups(throwSearch(new Float64Array(FIRST), new Float64Array(air()), new Float64Array(target()), method, most, 3), 8)
        .map((t) => ({ speed: t.slice(0, 3), off: t[3], slope: t.slice(4, 7), throws: t[7], air: air() }));
      const [tape, changes, luck] = [run("tape", TRIES), run("differences", TRIES), run("luck", LUCKY)];
      tries = search.value === "luck" ? luck : tape;
      const line = (name, color, all) => ({ name, color, points: all.map((t) => [t.throws, Math.max(t.off, 1e-4)]) });
      chart.update({ series: [line("Slope from the tape", "s1", tape), line("Slope from small changes", "s2", changes), line("Luck", "s3", luck)] });
      seen = [];
    } else {
      const measured = throwSeen(new Float64Array(SEEN), new Float64Array(air()), EVERY, NOISE, 7);
      seen = groups(measured, 3);
      tries = groups(throwFindAir(new Float64Array(SEEN), measured, EVERY, new Float64Array(CALM), ROUNDS), 4)
        .map(([d, x, z, off], i) => ({ speed: SEEN, air: [d, x, z], off, throws: i + 1 }));
      chart.update({ series: [{ name: "Distance", color: "s1", points: tries.map((t) => [t.throws, t.off]) }] });
    }
    paths = tries.map((t) => way(t.speed, t.air));
    if (fresh) steps.restart();
    steps.setMax(tries.length - 1, tries.length - 1);
  }

  const cells = (tag, texts) => texts.map((text, i) => h(i ? tag : "th", {}, text));
  function show() {
    const now = tries[steps.step];
    if (!now) return;
    clock = 0;
    view.dirty = true;
    numbers.set({ off: now.off < 0.01 ? `${digits(1000 * now.off, 2)} mm` : `${digits(now.off)} m`, throws: now.throws });
    const last = steps.step === tries.length - 1;
    if (task.value === "wind") {
      const truth = air();
      table.replaceChildren(
        h("thead", {}, h("tr", {}, ...cells("th", ["", "Guess", "Truth"]))),
        h("tbody", {}, ...["Drag", "Wind along", "Wind from the side"].map((name, i) =>
          h("tr", {}, ...cells("td", [name, signed(now.air[i], 3), signed(truth[i], 3)])))));
      say(steps.step === 0 ? "The dots are places of a ball that somebody measured, each with an error of about 5 cm. The first guess is calm air, and the ball flies somewhere else."
        : last ? `This air explains the dots up to ${digits(100 * now.off, 2)} cm, which is about the error of the measurement. ${drag.value ? "" : "Without drag, the wind does not touch the ball, so nobody can find it out from the way."}`
          : "Three slopes tell how each place moves with the drag and both parts of the wind. The next guess is the air that fits best if these slopes stay the same.");
      return;
    }
    const by = (method) => [...throwSlope(new Float64Array(now.speed), new Float64Array(now.air), new Float64Array(target()), method)].slice(1);
    const [tape, changes] = [by("tape"), by("differences")];
    table.replaceChildren(
      h("thead", {}, h("tr", {}, ...cells("th", ["", "Speed", "Slope, tape", "Slope, changes"]))),
      h("tbody", {}, ...PARTS.map((name, i) =>
        h("tr", {}, ...cells("td", [name, `${signed(now.speed[i], 3)} m/s`, tape[i].toFixed(6).replace("-", "−"), changes[i].toFixed(6).replace("-", "−")])))));
    if (search.value === "luck") {
      say(steps.step === 0 ? "Luck changes the speed at random and keeps what lands closer. The steps here are only the lucky throws."
        : `Throw ${now.throws} was better than all before. ${last ? "" : "Then come some that are worse, until the next lucky one."}`);
    } else if (last) {
      say(now.off < 0.01 ? `Throw ${now.throws} lands within a centimeter of the target. With small changes instead of the tape, each step needs four throws, so ${4 * now.throws} in total.`
        : `After ${now.throws} throws, the ball still misses the target. With so much wind, the slope leads to a place where no small change of the throw helps.`);
    } else {
      const strongest = tape.map(Math.abs).indexOf(Math.max(...tape.map(Math.abs)));
      const more = tape[strongest] < 0;
      say(`One m/s ${more ? "more" : "less"} ${["forward", "up", "sideways"][strongest]} would land the ball about ${digits(Math.abs(tape[strongest]), 2)} m closer. The green arrow shows the change of all three parts together.`);
    }
  }

  // The target lies on the ground, so the pointer moves it there.
  draggable(view, () => (task.value === "hit" ? [{
    at: [far.value, 0, side.value],
    reach: 34,
    move: (_, event) => {
      const { origin, direction } = view.ray(event);
      const t = -origin[1] / direction[1];
      if (!(t > 0)) return;
      far.value = origin[0] + t * direction[0];
      side.value = origin[2] + t * direction[2];
      load(false);
    },
  }] : []));

  function ring(center, radius, color, width) {
    const points = Array.from({ length: 33 }, (_, i) => {
      const a = (Math.PI * i) / 16;
      return [center[0] + radius * Math.cos(a), 0, center[1] + radius * Math.sin(a)];
    });
    view.path(points, color, width, { lift: -50 });
  }

  function draw() {
    const now = tries[steps.step];
    const path = paths[steps.step];
    view.clear();
    for (let x = 0; x <= 24; x += 2) view.line([x, 0, -10], [x, 0, 10], colors.line, 1, { lift: -1e4 });
    for (let z = -10; z <= 10; z += 2) view.line([0, 0, z], [24, 0, z], colors.line, 1, { lift: -1e4 });
    // The wind blows over the field.
    const [wx, wz] = [along.value, across.value];
    if (task.value === "hit" && (wx || wz)) {
      view.arrow([6, 2, -10], [0.35 * wx, 0, 0.35 * wz], colors.muted, 2.5);
      view.text([6, 2, -10], "Wind", { dx: -10, dy: -10, color: colors["ink-2"] });
    }
    if (task.value === "hit") {
      for (const r of [0.35, 0.9]) ring(target(), r, colors.s2, 2.5);
      view.dot([far.value, 0, side.value], 4, colors.s2, { lift: -40 });
    }
    paths.slice(0, steps.step).forEach((old, i) => view.path(old.filter((_, k) => k % 3 === 0 || k === old.length - 1), fade(colors.muted, 0.25 + (0.4 * i) / steps.step), 1.5));
    for (const place of seen) view.dot(place, 3.5, colors.s2);
    view.path(path.filter((_, k) => k % 2 === 0 || k === path.length - 1), colors.s1, 2.5, { lift: 1 });
    // A small person of lines, so that the height of the hand is clear.
    view.line([0, 0, 0], [0, 1.5, 0], colors.ink, 3);
    const at = path[Math.min(path.length - 1, Math.floor(clock / tick))];
    view.ball(at, 0.22, colors.s1);
    if (task.value === "hit") {
      view.arrow([0, 1.5, 0], now.speed.map((v) => 0.25 * v), colors.ink, 2, 20);
      const next = tries[steps.step + 1];
      if (next && search.value === "tape") {
        const from = now.speed.map((v, i) => 0.25 * v + (i === 1 ? 1.5 : 0));
        view.arrow(from, next.speed.map((v, i) => 0.25 * (v - now.speed[i])), colors.s3, 3, 25);
      }
    }
    view.flush();
  }

  load(true);
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      const path = paths[steps.step];
      const flying = clock < path.length * tick;
      if (flying) clock += PACE * dt;
      if (flying || view.dirty) draw();
      view.dirty = false;
    },
  };
}
