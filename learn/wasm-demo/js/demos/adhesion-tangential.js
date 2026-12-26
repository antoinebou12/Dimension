// Sideways force of glue and of friction over the distance that a part has moved.

import { lineChart } from "../chart.js";
import { controls, digits, h, readouts } from "../ui.js";

export function mount(root, wasm) {
  const row = controls(root);
  const yCtrl = row.slider("Distance", { min: 0, max: 0.25, step: 0.002, value: 0.08, format: (v) => `${v.toFixed(3)} m` }, update);
  const muSCtrl = row.slider("Grip at rest", { min: 0.1, max: 1.5, step: 0.05, value: 0.9, format: (v) => v.toFixed(2) }, update);
  const muKCtrl = row.slider("Grip in motion", { min: 0.1, max: 1.2, step: 0.05, value: 0.35, format: (v) => v.toFixed(2) }, update);
  const epsCtrl = row.slider("Full force after", { min: 0.04, max: 0.14, step: 0.005, value: 0.1, format: (v) => `${v.toFixed(3)} m` }, update);

  const pair = h("div", { class: "pair" });
  root.append(pair);
  const rawChart = lineChart(pair, { title: "Share of the full force", x: "Distance (m)", y: "Share", height: 245 });
  const muChart = lineChart(pair, { title: "Force for each newton across the surface", x: "Distance (m)", y: "Force", height: 245 });

  const out = readouts(root, {
    mu: "Grip μ",
    fric: "Friction",
    adh: "Glue",
    ratio: "Glue compared with friction",
    state: "The glue",
  });

  const live = h("div", { class: "formulas" });
  root.append(live);

  function update() {
    const muS = muSCtrl.value;
    const muK = muKCtrl.value;
    const eps = epsCtrl.value;
    const y = Math.min(yCtrl.value, 2.5 * eps);

    const data = wasm.adhesionTangentialCurve(muS, muK, eps, 120);
    const pt = wasm.adhesionTangentialPoint(y, muS, muK, eps);
    const [mu, , f1, , f1a, , muF1, , muA1] = pt;

    const sFric = [];
    const sAdh = [];
    const sMu = [];
    const sMuFric = [];
    const sMuAdh = [];
    for (let i = 0; i < data.length; i += 6) {
      const x = Number(data[i].toFixed(4));
      sMu.push([x, data[i + 1]]);
      sFric.push([x, data[i + 2]]);
      sAdh.push([x, data[i + 3]]);
      sMuFric.push([x, data[i + 4]]);
      sMuAdh.push([x, data[i + 5]]);
    }

    rawChart.update({
      marker: Number(y.toFixed(4)),
      series: [
        { name: "Friction", color: "s1", points: sFric },
        { name: "Glue", color: "s2", points: sAdh },
      ],
    });

    muChart.update({
      marker: Number(y.toFixed(4)),
      series: [
        { name: "Grip μ", color: "s3", points: sMu, quiet: true },
        { name: "Friction", color: "s1", points: sMuFric },
        { name: "Glue", color: "s2", points: sMuAdh },
      ],
    });

    const pct = muF1 > 1e-6 ? `${Math.round((100 * muA1) / muF1)}%` : "0%";
    const state = y >= 2 * eps ? "Broken" : y > eps ? "Weakens" : "Holds";
    out.set({
      mu: digits(mu, 3),
      fric: digits(muF1, 3),
      adh: digits(muA1, 3),
      ratio: pct,
      state,
    });

    live.replaceChildren(
      h(
        "div",
        { class: "formula live" },
        `friction = ${digits(mu, 3)} · ${digits(f1, 3)} = ${digits(muF1, 3)}, glue = ${digits(mu, 3)} · ${digits(f1a, 3)} = ${digits(muA1, 3)}`,
      ),
    );
  }

  update();
  return { redraw: update };
}
