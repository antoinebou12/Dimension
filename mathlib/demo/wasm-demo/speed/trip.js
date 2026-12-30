// A trip to the graphics card and back next to the processor, with times that were measured once.

import { View, colors, fade, mix } from "../../demos/js/view.js";
import { label } from "../../demos/js/plot.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { short } from "./curves.js";
import { count, crossing, duration } from "./meter.js";
import { COMPUTER, TRIPS } from "./recorded.js";

const ROUNDS = [1, 10, 100, 1000];
/** Seconds that the slower one takes in the picture. */
const SHOW = 3.6;
const clamp = (t) => Math.max(0, Math.min(1, t));

/** Times of the processor and of the parts of the trip, for a place in the lists. */
function times(i, rounds) {
  const [whole, ...parts] = TRIPS.card[rounds][i];
  const sum = parts.reduce((a, b) => a + b, 0);
  // The parts were measured with stops. Without them, the trip is a bit shorter.
  const [there, work, back] = parts.map((part) => (part / sum) * whole);
  return { processor: rounds * TRIPS.processor[i], card: whole, there, work, back };
}

/** The length from which on the card is faster, or null. */
function border(rounds) {
  const curve = (key) => TRIPS.lengths.map((n, i) => [n, times(i, rounds)[key]]);
  return crossing(curve("processor"), curve("card"));
}

export function mount(root) {
  const state = { i: 9, rounds: 100, time: 0 };
  const rounds = choice(root, "Additions", ROUNDS.map((n) => [n, n === 1 ? "1 addition" : `${n.toLocaleString("en-US")} additions`]), state.rounds,
    (n) => change({ rounds: n }));
  const canvas = stage(root, "Numbers travel to the graphics card and back, while the processor starts at once. Below, a bar for each time.", "trip");
  const view = new View(canvas, { flat: true, orbit: false });
  legend(root, [["s1", "The processor computes"], ["s2", "Copying"], ["s3", "The graphics card computes"]]);
  const row = controls(root);
  const last = TRIPS.lengths.length - 1;
  const length = row.slider("Numbers in each list", { min: 0, max: last, value: state.i, format: (i) => count(TRIPS.lengths[i]) }, (i) => change({ i }));
  row.button("Play again", () => change());
  const numbers = readouts(root, { processor: "Processor", card: "Trip to the card", copying: "Copying takes" });
  const say = caption(root);
  root.append(h("h3", {}, "Who is done first?"));
  const map = stage(root, "A table of all lengths and counts of additions. Blue where the processor is faster, green where the graphics card is.", "map");
  const table = new View(map, { flat: true, orbit: false });
  root.append(h("p", { class: "units" }, `Tap a field. All times come from ${COMPUTER}, in the browser Edge. That PC was busy with other work, so they are rough.`));

  let now = times(state.i, state.rounds);

  function change(next = {}) {
    Object.assign(state, next, { time: matchMedia("(prefers-reduced-motion: reduce)").matches ? 1 : 0 });
    now = times(state.i, state.rounds);
    rounds.value = state.rounds;
    length.value = state.i;
    view.dirty = table.dirty = true;
    const copying = (now.there + now.back) / now.card;
    numbers.set({ processor: duration(now.processor), card: duration(now.card), copying: `${Math.round(100 * copying)}% of the trip` });
    const factor = Math.max(now.processor / now.card, now.card / now.processor);
    const much = factor < 1.15 ? "Both are done at about the same time." : now.card < now.processor
      ? `The trip pays off: the card is ${times1(factor)} as fast, with copying.`
      : `The trip does not pay off: the processor is ${times1(factor)} as fast.`;
    const from = border(state.rounds);
    const work = state.rounds === 1 ? "one addition" : `${state.rounds.toLocaleString("en-US")} additions`;
    say(`${much} ${from ? `With ${work}, the border is at about ${count(Number(from.toPrecision(1)))} numbers.` : `With ${work}, no list in this table is long enough.`}`);
  }

  map.addEventListener("click", (event) => {
    const box = map.getBoundingClientRect();
    const { left, top, wide, tall } = fields(table);
    const [i, k] = [Math.floor((event.clientX - box.left - left) / wide), Math.floor((event.clientY - box.top - top) / tall)];
    if (i >= 0 && i <= last && ROUNDS[k]) change({ i, rounds: ROUNDS[k] });
  });

  change();
  return {
    frame(dt) {
      if (state.time < 1) {
        state.time = Math.min(1, state.time + dt / SHOW);
        view.dirty = true;
      }
      if (view.dirty) drawTrip(view, now, state);
      if (table.dirty) drawMap(table, state);
      view.dirty = table.dirty = false;
    },
    redraw: () => (view.dirty = table.dirty = true),
  };
}

const times1 = (factor) => `${factor < 10 ? Number(factor.toFixed(1)) : Math.round(factor)} times`;

/** Both places with the road between them, and the bars. */
function drawTrip(view, now, { i, time }) {
  const { context: c, width, height } = view;
  view.clear();
  const longest = Math.max(now.processor, now.card);
  const t = time * longest;
  const small = width < 480;
  const box = { w: Math.min(190, 0.31 * width), h: 0.4 * height, y: 34 };
  const [left, right] = [small ? 12 : 0.07 * width, width - (small ? 12 : 0.07 * width) - box.w];

  const road = box.y + 0.5 * box.h;
  c.fillStyle = mix(colors.stage, colors.line, 0.55);
  c.fillRect(left + box.w, road - 13, right - left - box.w, 26);
  c.setLineDash([9, 9]);
  c.beginPath();
  c.moveTo(left + box.w, road);
  c.lineTo(right, road);
  c.strokeStyle = colors.stage;
  c.lineWidth = 2;
  c.stroke();
  c.setLineDash([]);

  const place = (x, title, tint) => {
    c.beginPath();
    c.roundRect(x, box.y, box.w, box.h, 8);
    c.fillStyle = mix(tint, colors.stage, 0.88);
    c.fill();
    c.strokeStyle = tint;
    c.lineWidth = 1.5;
    c.stroke();
    label(c, x + box.w / 2, box.y - 10, title, { align: "center", color: colors.ink });
  };
  place(left, "Processor", colors.s1);
  place(right, "Graphics card", colors.s3);

  // The processor fills one number after the other, and the card all of them at once.
  const cells = (x, cols, rows, fill) => {
    const size = Math.min((box.w - 20) / cols, (box.h - 20) / rows);
    const [x0, y0] = [x + (box.w - cols * size) / 2, box.y + (box.h - rows * size) / 2];
    for (let k = 0; k < cols * rows; k++) {
      c.fillStyle = fill(k, cols * rows);
      c.fillRect(x0 + (k % cols) * size + 1, y0 + Math.floor(k / cols) * size + 1, size - 2, size - 2);
    }
  };
  const empty = mix(colors.stage, colors.line, 0.8);
  const done = clamp(t / now.processor);
  cells(left, 8, 4, (k, all) => (k < Math.floor(done * all + 1e-6) ? colors.s1 : empty));
  const work = clamp((t - now.there) / now.work);
  const busy = work > 0 && work < 1;
  cells(right, 16, 8, () => (work >= 1 ? colors.s3 : busy ? mix(empty, colors.s3, work) : empty));

  const there = clamp(t / now.there);
  const back = clamp((t - now.there - now.work) / now.back);
  if ((there > 0 && there < 1) || (back > 0 && back < 1)) {
    const size = 16 + 1.6 * i;
    const way = back > 0 ? 1 - back : there;
    const x = left + box.w - size / 2 + way * (right - left - box.w);
    c.beginPath();
    c.roundRect(x, road - size / 2, size, size, 4);
    c.fillStyle = back > 0 ? colors.s3 : colors.s2;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();
    if (back < 0.95) label(c, x + size / 2, road - size / 2 - 7, back > 0 ? "results" : "numbers", { align: "center", light: true, color: colors.muted });
  }

  bars(c, now, t, [small ? 12 : 0.07 * width, width - (small ? 12 : 0.07 * width)], box.y + box.h + 0.09 * height, height);
}

/** One line of time for each place, up to now. */
function bars(c, now, t, [left, right], top, height) {
  const longest = Math.max(now.processor, now.card);
  const px = (ms) => left + (ms / longest) * (right - left);
  const tall = Math.min(24, 0.08 * height);
  const gap = (height - top - 14) / 2;
  const rows = [
    ["Processor", [[now.processor, "s1", ""]]],
    ["Graphics card", [[now.there, "s2", "there"], [now.work, "s3", "compute"], [now.back, "s2", "back"]]],
  ];
  rows.forEach(([name, parts], k) => {
    const y = top + k * gap + 18;
    const whole = parts.reduce((sum, [ms]) => sum + ms, 0);
    label(c, left, y - 6, t >= whole ? `${name}: ${duration(whole)}` : name, {});
    let from = 0;
    for (const [ms, color, text] of parts) {
      const [x0, x1] = [px(from), px(from + ms)];
      c.fillStyle = fade(colors[color], 0.18);
      c.fillRect(x0, y, Math.max(1, x1 - x0 - 1), tall);
      c.fillStyle = colors[color];
      const upTo = px(Math.min(from + ms, t));
      if (upTo > x0) c.fillRect(x0, y, Math.max(1.5, upTo - x0 - 1), tall);
      c.font = "600 12px system-ui, sans-serif";
      if (text && x1 - x0 > c.measureText(text).width + 10) {
        c.textAlign = "center";
        c.fillStyle = upTo > (x0 + x1) / 2 + 10 ? "#ffffff" : colors.ink;
        c.fillText(text, (x0 + x1) / 2, y + tall / 2 + 4);
      }
      from += ms;
    }
  });
}

/** Place and size of the fields of the table. */
function fields({ width, height }) {
  const [left, top] = [width < 480 ? 44 : 104, 8];
  return { left, top, wide: (width - left - 10) / TRIPS.lengths.length, tall: (height - top - 42) / ROUNDS.length };
}

function drawMap(view, state) {
  const { context: c, width } = view;
  view.clear();
  const { left, top, wide, tall } = fields(view);
  ROUNDS.forEach((rounds, k) => {
    const y = top + k * tall;
    label(c, left - 9, y + tall / 2 + 4, `${rounds.toLocaleString("en-US")}${width < 480 ? "" : rounds === 1 ? " addition" : " additions"}`, { align: "right", light: true, color: colors.muted });
    TRIPS.lengths.forEach((_, i) => {
      const { processor, card } = times(i, rounds);
      // Pale where both are close, and full from ten times as fast on.
      const lead = Math.log10(processor / card);
      c.fillStyle = mix(colors.stage, lead > 0 ? colors.s3 : colors.s1, 0.2 + 0.75 * clamp(Math.abs(lead)));
      c.fillRect(left + i * wide + 1, y + 1, wide - 2, tall - 2);
    });
  });
  c.strokeStyle = colors.ink;
  c.lineWidth = 2.5;
  c.strokeRect(left + state.i * wide + 1, top + ROUNDS.indexOf(state.rounds) * tall + 1, wide - 2, tall - 2);
  const every = Math.ceil(36 / wide);
  TRIPS.lengths.forEach((n, i) => {
    if (i % every) return;
    const text = n >= 2 ** 20 ? `${n / 2 ** 20}M` : `${n / 1024}K`;
    label(c, left + (i + 0.5) * wide, top + 4 * tall + 16, text, { align: "center", light: true, color: colors.muted });
  });
  label(c, left + (TRIPS.lengths.length * wide) / 2, top + 4 * tall + 33, width < 480 ? "numbers in each list, by additions" : "numbers in each list", { align: "center", light: true, color: colors.muted });
}
