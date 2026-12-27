// Ants with two ways to the food. Scent on the ground decides which one the next ant takes.

import { View, colors, fade } from "../view.js";
import { Plot } from "../plot.js";
import { strokePath } from "../fields.js";
import { Queue, box } from "../flat.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

const KINDS = [["both", "A short and a long way"], ["late", "The short way opens late"], ["equal", "Two equal ways"]];
const NEST = [-3.5, 0];
const FOOD = [3.5, 0];
/** All ants leave the nest within this time. The short way takes one unit of time. */
const START = 10;
const OPENS = 20;
/** Time that the chart shows, and that the many colonies get. With equal ways, it takes longer to agree. */
const END = 60;
const AGREE = 400;
const COLONIES = 100;

/** Points of a way that is `times` as long as the simple bow, with more windings if it is longer. */
function road(side, times) {
  const points = (wind) => Array.from({ length: 401 }, (_, i) => {
    const t = i / 400;
    const bow = Math.sin(Math.PI * t);
    return [NEST[0] + (FOOD[0] - NEST[0]) * t, side * (1.1 * bow + wind * bow * Math.sin(14 * Math.PI * t))];
  });
  const lengthOf = (all) => all.slice(1).reduce((sum, [x, y], i) => sum + Math.hypot(x - all[i][0], y - all[i][1]), 0);
  const wanted = times * lengthOf(points(0));
  let [low, high] = [0, 3];
  for (let i = 0; i < 30; i++) {
    const middle = (low + high) / 2;
    lengthOf(points(middle)) < wanted ? (low = middle) : (high = middle);
  }
  const all = points(low);
  const at = [0];
  all.slice(1).forEach(([x, y], i) => at.push(at[i] + Math.hypot(x - all[i][0], y - all[i][1])));
  return { all, at, whole: at.at(-1) };
}

/** Place and direction after a part of the way from 0 to 1. */
function walk({ all, at, whole }, part) {
  let [low, high] = [0, all.length - 1];
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    at[middle] <= part * whole ? (low = middle) : (high = middle);
  }
  const t = (part * whole - at[low]) / (at[high] - at[low]);
  const [[x0, y0], [x1, y1]] = [all[low], all[high]];
  const size = Math.hypot(x1 - x0, y1 - y0);
  return { place: [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t], along: [(x1 - x0) / size, (y1 - y0) / size] };
}

export function mount(root, { AntBridge }) {
  const kind = choice(root, "Ways", KINDS, "both", () => restart());
  const view = new View(stage(root, "Ants walk on two ways between their nest and food. Scent marks both ways"), { flat: true, target: [0, 0.45, 0], fit: [4.4, 2.35] });
  legend(root, [["s1", "Scent on the ground"], ["s3", "Ants with food"], ["muted", "Ants on their way out"]]);
  const chart = new View(stage(root, "The chance that an ant takes the lower way, over time", "low"), { flat: true });
  const say = caption(root);
  const row = controls(root);
  const count = row.slider("Ants", { min: 5, max: 200, step: 5, value: 60 }, () => restart());
  const long = row.slider("The long way is longer by", { min: 1.2, max: 2.6, step: 0.1, value: 2, format: (v) => `${digits(v, 2)} times` }, () => restart());
  const fading = row.slider("Scent lost per unit of time", { min: 0, max: 0.8, step: 0.05, value: 0, format: (v) => `${Math.round(100 * v)}%` }, () => {
    bridge.setFading(fading.value);
    survey();
  });
  const speed = row.slider("Speed", { min: 0.25, max: 6, step: 0.25, value: 1.5, format: (v) => `${v}×` });
  row.button("Start again", () => {
    seed += 1;
    restart();
  });
  const out = readouts(root, { time: "Time", chance: "Next ant takes the lower way", lower: "Scent on the lower way", upper: "Scent on the upper way" });
  root.append(h("h3", {}, `${COLONIES} colonies`));
  const strip = new View(stage(root, `Which way each of ${COLONIES} colonies uses in the end`, "strip"), { flat: true });
  const tell = caption(root);
  const queue = new Queue(5);

  let seed = 1;
  let bridge;
  let roads;
  let time;
  let history;
  /** The chance of the lower way in the end, for each colony that is done. */
  let ends = [];

  const lengths = () => [1, kind.value === "equal" ? 1 : long.value];

  function colony(number) {
    const made = new AntBridge(...lengths(), count.value, START, number);
    made.setFading(fading.value);
    if (kind.value === "late") made.setOpen(0, false);
    return made;
  }

  function survey() {
    ends = [];
    queue.start(COLONIES, (i) => {
      const other = colony(1000 + i);
      const until = kind.value === "equal" ? AGREE : OPENS + END;
      for (let t = 0; t < until; t += 0.05) {
        if (kind.value === "late" && t >= OPENS) other.setOpen(0, true);
        other.step(0.05);
      }
      ends.push(other.chance);
      other.free();
      strip.dirty = true;
    });
  }

  function restart() {
    bridge?.free();
    bridge = colony(seed);
    roads = [road(-1, 1), road(1, lengths()[1])];
    [time, history] = [0, []];
    long.input.disabled = kind.value === "equal";
    survey();
    view.dirty = strip.dirty = true;
  }

  function sentence() {
    const { chance } = bridge;
    const [lower, upper] = bridge.scent();
    if (kind.value === "late" && time < OPENS) return "The short way is still closed, so all ants mark the long way.";
    if (kind.value === "late" && chance < 0.1) return "The short way is open now, but the scent is on the long way. Almost no ant tries the new one, so the colony stays with its old habit.";
    if (lower + upper < 1) return "Nothing is marked yet. Each ant takes one of the ways by chance.";
    const [name, other] = kind.value === "equal" ? ["lower", "upper"] : ["short", "long"];
    if (chance > 0.9) return `Almost all ants take the ${name} way now, although no ant has compared the two.`;
    if (chance < 0.1) return `This colony has settled on the ${other} way${kind.value === "equal" ? ". Both are equally long, so chance decided" : ", because by chance too many of its first ants went there"}.`;
    if (fading.value > 0.5) return "The scent is gone before the next ants can follow it, so there is no trail.";
    return kind.value === "equal" ? "Both ways are equally long. A small lead by chance attracts more ants, and grows." : "Ants on the short way are back first. So it is marked earlier, and the next ants prefer it.";
  }

  function draw() {
    view.clear();
    const scent = bridge.scent();
    roads.forEach(({ all }, way) => {
      const closed = way === 0 && kind.value === "late" && time < OPENS;
      strokePath(view, all, closed ? colors.muted : colors.line, closed ? 1.5 : 3, { dash: closed ? [4, 6] : [], lift: -3 });
      const amount = scent[way] / (scent[way] + 60);
      if (amount > 0.005) strokePath(view, all, fade(colors.s1, 0.15 + 0.4 * amount), 3 + 19 * amount, { lift: -2 });
      if (closed) view.text([0, -1.1, 0], "closed", { dx: 0, dy: 18, align: "center", color: colors.muted });
    });
    const ants = bridge.ants();
    let nest = 0;
    for (let i = 0; i < ants.length; i += 3) {
      const [way, home, walked] = [ants[i], ants[i + 1], ants[i + 2]];
      if (walked < 0) {
        nest += 1;
        continue;
      }
      const part = Math.min(1, walked / lengths()[way]);
      const { place, along } = walk(roads[way], home ? 1 - part : part);
      // Ants keep to one side of the road, each a little different, so that they do not hide.
      const side = (home ? 1 : -1) * (0.05 + 0.07 * ((i * 0.618) % 1));
      const at = [place[0] - along[1] * side, place[1] + along[0] * side, 0];
      const body = [along[0] * 0.05, along[1] * 0.05];
      view.line([at[0] - body[0], at[1] - body[1], 0], [at[0] + body[0], at[1] + body[1], 0], home ? colors.s3 : colors.muted, 4, { lift: home ? 2 : 1 });
    }
    view.dot([...NEST, 0], 17, colors.ink, { lift: 3 });
    view.dot([...FOOD, 0], 17, colors.s3, { lift: 3 });
    view.text([...NEST, 0], "Nest", { dx: 0, dy: 36, align: "center" });
    view.text([...FOOD, 0], "Food", { dx: 0, dy: 36, align: "center" });
    if (nest) view.text([...NEST, 0], `${nest} still inside`, { dx: -14, dy: -26, align: "left", color: colors.muted });
    view.flush();

    chart.clear();
    const plot = new Plot(chart, { x: [0, Math.max(END, time)], y: [0, 1], box: [48, 24, -14, -40] });
    plot.axes({ x: "Time", y: "Chance to take the lower way", formatY: (v) => `${Math.round(100 * v)}%` });
    if (kind.value === "late") {
      plot.line([[OPENS, 0], [OPENS, 1]], colors.muted, 1.5, [4, 4]);
      plot.label(plot.px(OPENS) + 6, plot.top + 14, "The short way opens", { color: colors.muted, light: true });
    }
    plot.line(history, colors.s1, 2.5);
    if (history.length) plot.dot(history.at(-1), 5, colors.s1);
    out.set({ time: time.toFixed(0), chance: `${Math.round(100 * bridge.chance)}%`, lower: digits(scent[0]), upper: digits(scent[1]) });
    say(sentence());
  }

  function drawStrip() {
    strip.clear();
    const wide = strip.width / COLONIES;
    ends.forEach((chance, i) => box(strip.context, i * wide + 0.5, 2, wide - 1, strip.height - 4, {
      fill: chance > 0.9 ? colors.s1 : chance < 0.1 ? colors.s2 : fade(colors.muted, 0.5), radius: 2,
    }));
    const [lower, upper] = [ends.filter((v) => v > 0.9).length, ends.filter((v) => v < 0.1).length];
    const names = kind.value === "equal" ? ["the lower way", "the upper way"] : ["the short way", "the long way"];
    const rest = ends.length - lower - upper;
    tell(`${queue.done ? "In the end" : "So far"}, ${lower} colonies use ${names[0]} (blue), ${upper} use ${names[1]} (orange)${rest ? `, and ${rest} did not agree on one (gray)` : ""}.`);
  }

  restart();
  return {
    redraw: () => (view.dirty = chart.dirty = strip.dirty = true),
    frame(dt) {
      const until = time + dt * speed.value;
      while (time < until) {
        const step = Math.min(0.02, until - time);
        if (kind.value === "late" && time < OPENS && time + step >= OPENS) bridge.setOpen(0, true);
        bridge.step(step);
        time += step;
      }
      if (!history.length || time - history.at(-1)[0] > 0.2) history.push([time, bridge.chance]);
      draw();
      if (queue.run() || strip.dirty) drawStrip();
      view.dirty = chart.dirty = strip.dirty = false;
    },
  };
}
