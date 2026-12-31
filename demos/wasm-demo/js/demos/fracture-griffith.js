// A plate with a crack: how long it may get before it runs, in brittle and in ductile materials.

import { View, colors, draggable, fade, mix } from "../view.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";

/** Young's modulus and yield stress in Pa, Poisson's ratio, and energy for a crack in J/m². Glass breaks before it flows. */
const STUFF = {
  glass: { name: "Glass", young: 70e9, poisson: 0.22, cost: 8, flows: null, pull: 40 },
  acrylic: { name: "Acrylic glass", young: 3e9, poisson: 0.37, cost: 400, flows: 70e6, pull: 30 },
  aluminium: { name: "Aluminium", young: 70e9, poisson: 0.33, cost: 12e3, flows: 270e6, pull: 150 },
  steel: { name: "Steel", young: 210e9, poisson: 0.3, cost: 100e3, flows: 300e6, pull: 200 },
};
/** Half of the plate in the picture, where 1 is the longest crack that holds. */
const [WIDE, HIGH] = [2.3, 1.25];
const POINTS = 60;

/** A length in a unit that fits. */
function length(meters) {
  for (const [size, unit] of [[1, "m"], [1e-2, "cm"], [1e-3, "mm"], [1e-6, "µm"]]) if (meters >= size || unit === "µm") return `${digits(meters / size, 2)} ${unit}`;
}

export function mount(root, { griffithPlate, crackFlows }) {
  const pick = choice(root, "Material", Object.entries(STUFF).map(([id, { name }]) => [id, name]), "glass", (id) => {
    pull.value = STUFF[id].pull;
    heal();
  });
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = [h("div"), h("div")];
  pair.append(left, right);
  const canvas = stage(left, "A plate with a crack in the middle that is pulled up and down. Drag an end of the crack.", "low");
  legend(left, [["ink", "Crack"], ["s2", "The material flows"], ["low", "Pull"]]);
  const chart = stage(right, "The energy against the length of the crack: its cost, what the plate gives back, and the sum", "low");
  legend(right, [["s1", "Cost of the new sides"], ["s3", "Given back by the plate"], ["s2", "Both together"]]);
  const say = caption(root);
  const bar = controls(root);
  const pull = bar.slider("Pull", { min: 5, max: 400, step: 5, value: STUFF.glass.pull, format: (v) => `${v} N/mm²` }, () => change());
  const long = bar.slider("Length of the crack", { min: 0.05, max: 1.6, step: 0.01, value: 0.55, format: (v) => `${Math.round(100 * v)} % of the critical one` }, () => change());
  bar.button("New plate", () => heal());
  const numbers = readouts(root, { now: "Length of the crack", critical: "Longest that holds", zone: "Zone that flows at each end", kind: "It breaks" });
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [2.5, 1.95] });
  const plot = new View(chart, { flat: true });
  let axes = null;
  /** How far the crack has run, in critical lengths, or null while it holds. */
  let run = null;
  let state = {};

  function heal() {
    run = null;
    if (long.value > 0.95) long.value = 0.55;
    change();
  }

  function change() {
    if (long.value < 1) run = null;
    const { young, poisson, cost, flows } = STUFF[pick.value];
    const stress = 1e6 * pull.value;
    const lengths = Float64Array.from({ length: POINTS }, (_, i) => (2 * i) / (POINTS - 1));
    const [critical] = griffithPlate(stress, young, cost, new Float64Array());
    const curve = griffithPlate(stress, young, cost, lengths.map((x) => x * critical));
    const now = long.value * critical;
    // The intensity at both ends, and the zone where the stress is above the yield stress.
    const intensity = stress * Math.sqrt((Math.PI * now) / 2);
    const zone = flows ? crackFlows(new Float64Array([intensity, 0, 0]), young, poisson, flows, 73) : null;
    state = { critical, curve, now, zone, whole: Boolean(flows) && stress >= flows };
    const wide = zone ? Math.max(...zone) : 0;
    numbers.set({
      now: length(now), critical: length(critical), zone: zone ? length(wide) : "none",
      kind: state.whole ? "not, it flows" : !flows ? "like glass, brittle" : wide > 0.002 ? "after it flowed, ductile" : "nearly brittle",
    });
    if (long.value >= 1 && run === null && !state.whole) run = long.value;
    view.dirty = true;
  }

  function explain() {
    const { name } = STUFF[pick.value];
    if (state.whole) return `At this pull, all of the ${name.toLowerCase()} flows, whether there is a crack or not. You see it bend long before it breaks. This is why bridges are made of steel.`;
    if (run !== null) return "The crack is over the hill. Each bit that it grows gives back more energy than it costs, so nothing stops it any more. In glass, it runs at 1500 m/s.";
    if (pick.value === "glass") return `A scratch of ${length(state.critical)} is enough to break this pane. Below that, it can wait for years. To cut glass, you only have to scratch it.`;
    return `The tip gets blunt, because the ${name.toLowerCase()} flows there. That costs ${pick.value === "acrylic" ? "50" : pick.value === "steel" ? "12,500" : "1500"} times more energy than new sides in glass, so the crack may be ${length(state.critical)} long.`;
  }

  function drawPlate() {
    view.clear();
    const half = 0.5 * (run ?? long.value);
    const broken = run !== null && half > WIDE;
    const apart = run === null ? 0.012 + 0.03 * long.value : broken ? 0.16 : 0.05;
    const body = mix(colors.shape, colors.stage, pick.value === "glass" || pick.value === "acrylic" ? 0.55 : 0.1);
    const lens = (sign) => Array.from({ length: 33 }, (_, i) => {
      const t = i / 16 - 1;
      return [half * t, sign * apart * Math.sqrt(Math.max(0, 1 - t * t)), 0];
    });
    for (const sign of [1, -1]) {
      const edge = broken ? [[-WIDE, sign * apart, 0], [WIDE, sign * apart, 0]] : [[-WIDE, 0, 0], ...lens(sign), [WIDE, 0, 0]];
      view.polygon([...edge, [WIDE, sign * HIGH, 0], [-WIDE, sign * HIGH, 0]], { fill: body, lift: 0 });
      view.path([[-WIDE, edge[0][1], 0], [-WIDE, sign * HIGH, 0], [WIDE, sign * HIGH, 0], [WIDE, edge.at(-1)[1], 0]], colors.muted, 1.5, { lift: 1 });
      view.path(broken ? edge : lens(sign), colors.ink, 2, { lift: 3 });
      for (let k = -2; k <= 2; k++) view.arrow([0.9 * k, sign * (HIGH + 0.05), 0], [0, sign * (0.16 + 0.4 * (pull.value / 400) ** 0.6), 0], colors.low, 3, 4);
    }
    if (state.whole) view.polygon([[-WIDE, -HIGH, 0], [WIDE, -HIGH, 0], [WIDE, HIGH, 0], [-WIDE, HIGH, 0]], { fill: fade(colors.s2, 0.45), lift: 2 });
    else if (state.zone && run === null) {
      for (const side of [1, -1]) {
        const ring = Array.from(state.zone, (r, i) => {
          const angle = Math.PI * ((2 * i) / (state.zone.length - 1) - 1);
          const far = r / state.critical;
          return [side * (half + far * Math.cos(angle)), far * Math.sin(angle), 0];
        });
        view.polygon(ring, { fill: fade(colors.s2, 0.75), stroke: colors.s2, width: 1, lift: 2 });
      }
    }
    // A round length as a scale.
    const about = 0.8 * state.critical;
    const step = 10 ** Math.floor(Math.log10(about));
    const round = [5, 2, 1].map((m) => m * step).find((v) => v <= about);
    const wide = round / state.critical;
    view.line([-WIDE + 0.12, -HIGH + 0.16, 0], [-WIDE + 0.12 + wide, -HIGH + 0.16, 0], colors.ink, 3, { lift: 5 });
    view.text([-WIDE + 0.12, -HIGH + 0.16, 0], length(round), { dx: 0, dy: -7 });
    view.flush();
  }

  function drawChart() {
    plot.clear();
    const { curve, critical } = state;
    const pairs = Array.from({ length: POINTS }, (_, i) => [(2 * i) / (POINTS - 1), curve[1 + 2 * i], curve[2 + 2 * i]]);
    const most = pairs.at(-1)[2];
    axes = new Plot(plot, { x: [0, 2], y: [-1.05 * most, 1.05 * most], box: [20, 26, -26, -36] });
    axes.axes({ x: "Length of the crack", y: "Energy", xs: [0, 0.5, 1, 1.5, 2], formatX: (v) => (v ? length(v * critical) : "0"), ys: [0], formatY: () => "0" });
    axes.stroke([[axes.px(1), axes.top], [axes.px(1), axes.bottom]], colors.line, 1.5, [4, 4]);
    axes.label(axes.px(1) + 6, axes.top + 12, "from here, it runs", { light: true, color: colors.muted });
    axes.clip(() => {
      axes.line(pairs.map(([x, cost]) => [x, cost]), colors.s1, 2);
      axes.line(pairs.map(([x, , back]) => [x, -back]), colors.s3, 2);
      axes.line(pairs.map(([x, cost, back]) => [x, cost - back]), colors.s2, 3);
      const x = Math.min(2, run ?? long.value);
      axes.dot([x, (most * (x - (x * x) / 2)) / 2], 7, colors.s2);
    });
  }

  const put = (x) => {
    run = null;
    long.value = Math.min(1.6, Math.max(0.05, x));
    change();
  };
  draggable(view, () => (run === null ? [1, -1].map((side) => ({ at: [(side * long.value) / 2, 0, 0], reach: 45, move: ([x]) => put(2 * Math.abs(x)) })) : []));

  change();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (run !== null && run < 2 * WIDE + 0.5) {
        run += (1 + 3 * run) * dt;
        view.dirty = true;
      }
      if (!view.dirty) return;
      view.dirty = false;
      say(explain());
      drawPlate();
      drawChart();
    },
  };
}
