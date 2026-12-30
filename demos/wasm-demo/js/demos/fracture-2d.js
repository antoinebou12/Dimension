// A testing machine that bends, pulls or shears a bar until it breaks, next to the force that it needs.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";

const [LENGTH, HEIGHT, DEPTH] = [0.12, 0.03, 0.01];
/** Milliseconds of computing for each picture. */
const BUDGET = 9;
const LOADS = [["bend", "Bend"], ["pull", "Pull"], ["shear", "Shear"]];
/** `larger`: how many times all ways are drawn longer. `pace`: steps for each second. `most`: the end of the test in meters. */
const KINDS = {
  glass: { name: "Glass", larger: 120, pace: 2400, most: 2e-4, pieces: 150 },
  ceramic: { name: "Ceramics", larger: 120, pace: 2400, most: 2e-4, pieces: 150 },
  metal: { name: "Aluminium", larger: 1.5, pace: 24000, most: 5e-3, pieces: 100 },
};
/** The steps after the break that are still shown. */
const AFTER = 1500;

export function mount(root, { BreakLab }) {
  const load = choice(root, "What the machine does", LOADS, "bend", () => restart(true));
  const canvas = stage(root, "A bar in a testing machine. Cracks run between its pieces", "wide");
  const view = new View(canvas, { flat: true, fit: [0.078, 0.036] });
  const bar = controls(root);
  const kind = bar.select("Material", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "glass", () => restart(true));
  const notch = bar.slider("Notch", { min: 0, max: 60, step: 10, value: 0, format: (v) => (v ? `${v} % of the height` : "none") }, () => restart());
  iconButton(bar, "again", "Another bar", () => {
    seed += 1;
    restart();
  });
  const numbers = readouts(root, { force: "Force", peak: "Strongest force", way: "Way of the machine", work: "Work of the machine", cracks: "Cracks and flow", parts: "Parts" });
  const say = caption(root);
  const chart = lineChart(root, { title: "The force that the bar resists with", x: "Way of the machine in micrometers", y: "Force", height: 220, format: newtons });
  let lab, run, before, corners, edges, rest;
  let seed = 4;

  /** A new bar. The curve of the bar before stays if it was of the same kind. */
  function restart(other = false) {
    before = other ? null : run?.points.length > 5 ? run : before;
    lab?.free();
    lab = new BreakLab(load.value, kind.value, new Float64Array([LENGTH, HEIGHT, DEPTH]), notch.value / 100, KINDS[kind.value].pieces, seed);
    [corners, edges, rest] = [lab.corners(), lab.edges(), lab.outlines(1)];
    run = { notch: notch.value, points: [[0, 0]], peak: 0, work: 0, debt: 0, sum: [0, 0], after: 0, steps: 0 };
    draw();
    report();
  }

  const over = () => run.after > AFTER || lab.way > KINDS[kind.value].most;

  function advance(dt) {
    const chunk = 40;
    run.debt = Math.min(run.debt + KINDS[kind.value].pace * dt, 2000);
    const start = performance.now();
    while (run.debt >= chunk && !over() && performance.now() - start < BUDGET) {
      const way = lab.way;
      lab.advance(chunk);
      run.debt -= chunk;
      run.work += lab.force * (lab.way - way);
      run.sum = [run.sum[0] + lab.force, run.sum[1] + 1];
      if (lab.parts > 1) run.after += chunk;
      // Sound runs up and down the bar, so each point of the curve is a mean over a longer time.
      if (run.sum[1] < (kind.value === "metal" ? 15 : 5)) continue;
      run.force = run.sum[0] / run.sum[1];
      run.sum = [0, 0];
      run.points.push([lab.way * 1e6, run.force]);
      run.peak = Math.max(run.peak, run.force);
    }
    // The world waits for a slow computer.
    run.debt = Math.min(run.debt, chunk);
  }

  function draw() {
    view.dirty = false;
    view.clear();
    const { larger } = KINDS[kind.value];
    const [places, loads] = [lab.outlines(larger), lab.loads()];
    const body = mix(colors.shape, colors.s1, kind.value === "metal" ? 0 : kind.value === "glass" ? 0.4 : 0.12);
    machine(larger);
    const cracks = [];
    let start = 0;
    for (const count of corners) {
      const outline = Array.from({ length: count }, (_, k) => [places[2 * (start + k)], places[2 * (start + k) + 1], 0]);
      let most = 0;
      for (let k = 0; k < count; k++) {
        const bond = edges[start + k];
        if (bond < 0) continue;
        if (loads[bond] < 0) cracks.push([outline[k], outline[(k + 1) % count]]);
        else most = Math.max(most, loads[bond]);
      }
      const fill = mix(body, colors.s2, 0.9 * Math.sqrt(most));
      view.polygon(outline, { fill, stroke: mix(fill, colors.stage, 0.28) });
      start += count;
    }
    for (const [a, b] of cracks) view.line(a, b, colors.ink, 2.2, { lift: 1 });
    view.flush();
  }

  /** The jaws or rollers, and an arrow for the force. */
  function machine(larger) {
    const way = lab.way * larger;
    const steel = mix(colors.muted, colors.stage, 0.35);
    const block = (x, y, w, h) => view.polygon([[x - w, y - h, 0], [x + w, y - h, 0], [x + w, y + h, 0], [x - w, y + h, 0]], { fill: steel, lift: -2 });
    const long = run.peak > 0 ? 0.006 + 0.012 * Math.max(0, (run.force ?? 0) / run.peak) : 0.006;
    const label = newtons(run.force);
    const [w, h] = [LENGTH / 2, HEIGHT / 2];
    if (load.value === "bend") {
      const r = 0.0035;
      for (const x of [-0.9 * w, 0.9 * w]) view.ball([x, -h - r, -1], r, steel);
      view.ball([0, h + r - way, -1], r, steel);
      view.arrow([0, h + 2 * r + long - way, 0], [0, -long, 0], colors.s2, 3, 5);
      view.text([0, h + 2 * r + long - way, 0], label, { dx: 10, dy: 8 });
      return;
    }
    const [grip, side] = load.value === "pull" ? [0.8 * w, [way, 0]] : [0.25 * w, [0, -way]];
    const [middle, half] = [(grip + w) / 2 + 0.002, (w - grip) / 2 + 0.002];
    for (const y of [-1, 1]) {
      block(-middle, y * (h + 0.003), half, 0.0025);
      block(middle + side[0], y * (h + 0.003) + side[1], half, 0.0025);
    }
    if (load.value === "pull") {
      view.arrow([w + side[0], 0, 0], [0.75 * long, 0, 0], colors.s2, 3, 5);
      view.text([w + side[0], 0, 0], label, { dx: 0, dy: -14, align: "center" });
    } else {
      view.arrow([middle, h + 0.006 + long + side[1], 0], [0, -long, 0], colors.s2, 3, 5);
      view.text([middle, h + 0.006 + long + side[1], 0], label, { dx: 10, dy: 8 });
    }
  }

  function report() {
    const { larger } = KINDS[kind.value];
    const micro = lab.way * 1e6;
    numbers.set({
      force: newtons(run.force),
      peak: newtons(run.peak),
      way: micro < 1000 ? `${digits(micro)} µm` : `${digits(micro / 1000)} mm`,
      work: joules(run.work),
      cracks: joules(lab.cracks),
      parts: String(lab.parts),
    });
    const scale = `All ways are drawn ${larger} times longer.`;
    const metal = kind.value === "metal";
    if (lab.parts > 1 && over()) {
      const share = Math.round((100 * lab.cracks) / run.work);
      say(metal
        ? `Broken after ${digits(micro / 1000, 2)} mm. ${share} % of the work went into metal that has flowed and into the crack.`
        : `Broken. The cracks needed only ${share} % of the work. The rest was stored in the bar: it throws the parts apart and makes them ring.`);
    } else if (over()) say("The machine is at its end. The metal has flowed, but the parts still hold together.");
    else if (metal) say(`Orange pieces are near to breaking. The metal flows long before that, and then the force hardly grows any more. ${scale}`);
    else say(`Orange pieces are near to breaking. Each side holds until its energy is as large as that of a new crack. ${scale}`);
    const name = (r) => (r.notch ? `Notch ${r.notch} %` : "No notch");
    const series = [{ name: name(run), color: "s1", points: run.points }];
    if (before) series.unshift({ name: `${name(before)} (before)`, color: "muted", points: before.points, quiet: true });
    chart.update({ series });
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (over()) {
        if (view.dirty) draw();
        return;
      }
      advance(dt);
      draw();
      report();
    },
  };
}

const newtons = (x = 0) => `${digits(Math.max(0, x) / 1000)} kN`;
const joules = (x) => (x < 1 ? `${digits(1000 * Math.max(0, x))} mJ` : `${digits(x)} J`);
