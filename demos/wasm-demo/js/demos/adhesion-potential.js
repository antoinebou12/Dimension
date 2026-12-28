// Force and energy of one bond over the gap between the surfaces.

import { lineChart } from "../chart.js";
import { controls, digits as plain, h, readouts } from "../ui.js";

const digits = (x, n) => plain(x, n).replace("-", "−");

export function mount(root, wasm) {
  const row = controls(root);
  const gapCtrl = row.slider("Gap", { min: 0.02, max: 0.30, step: 0.002, value: 0.10, format: (v) => `${v.toFixed(3)} m` }, update);
  const dpCtrl = row.slider("Strongest at", { min: 0.05, max: 0.18, step: 0.005, value: 0.10, format: (v) => `${v.toFixed(3)} m` }, update);
  const daCtrl = row.slider("Ends at", { min: 0.16, max: 0.36, step: 0.005, value: 0.26, format: (v) => `${v.toFixed(3)} m` }, update);
  const yCtrl = row.slider("Stiffness", { min: 4, max: 30, step: 1, value: 14, format: (v) => `${v} N/m` }, update);

  const pair = h("div", { class: "pair" });
  root.append(pair);
  const forceChart = lineChart(pair, { title: "Force: above zero pushes, below zero pulls", x: "Gap d (m)", y: "Force (N)", height: 250 });
  const energyChart = lineChart(pair, { title: "Energy: the bond rests at the lowest point", x: "Gap d (m)", y: "Energy (J)", height: 250 });

  const out = readouts(root, {
    eq: "Resting gap",
    zone: "The bond",
    adh: "Pull of the glue",
    tot: "Push and pull together",
    peak: "Strongest pull",
  });

  const live = h("div", { class: "formulas" });
  root.append(live);

  function update() {
    const dp = Math.min(dpCtrl.value, daCtrl.value - 0.03);
    if (dp !== dpCtrl.value) dpCtrl.value = dp;
    const da = daCtrl.value;
    const dHat = dp * 0.85;
    const yStress = yCtrl.value;
    const epsC = 0.5;
    const kappa = 2.0 * yStress * epsC;
    const d = Math.min(gapCtrl.value, da * 1.15);

    const data = wasm.adhesionNormalCurve(dHat, kappa, dp, da, yStress, epsC, 120);
    const pt = wasm.adhesionNormalPoint(d, dHat, kappa, dp, da, yStress, epsC);
    const [dEq, a1, a2, maxF, , , , , aForce, totForce] = pt;

    const bF = [];
    const aF = [];
    const tF = [];
    const bU = [];
    const aU = [];
    const tU = [];
    // Clamp extreme barrier spikes near d -> 0 so the adhesion well stays readable.
    const fCap = maxF * 2.4;
    const uCap = maxF * da * 1.4;
    for (let i = 0; i < data.length; i += 7) {
      const x = Number(data[i].toFixed(4));
      bU.push([x, Math.min(uCap, data[i + 1])]);
      aU.push([x, data[i + 2]]);
      tU.push([x, Math.min(uCap, data[i + 3])]);
      bF.push([x, Math.min(fCap, data[i + 4])]);
      aF.push([x, data[i + 5]]);
      tF.push([x, Math.max(-fCap, Math.min(fCap, data[i + 6]))]);
    }

    forceChart.update({
      marker: Number(d.toFixed(4)),
      series: [
        { name: "Push", color: "s1", points: bF, quiet: true },
        { name: "Pull", color: "s2", points: aF, quiet: true },
        { name: "Together", color: "s3", points: tF },
      ],
    });

    energyChart.update({
      marker: Number(d.toFixed(4)),
      series: [
        { name: "Push", color: "s1", points: bU, quiet: true },
        { name: "Pull", color: "s2", points: aU },
        { name: "Together", color: "s3", points: tU },
      ],
    });

    const zone = d < dp ? "Holds" : d < da ? "Weakens" : "Broken";
    out.set({
      eq: `${dEq.toFixed(3)} m`,
      zone,
      adh: `${digits(-aForce, 3)} N`,
      tot: `${digits(totForce, 3)} N`,
      peak: `${digits(maxF, 3)} N`,
    });

    live.replaceChildren(
      h(
        "div",
        { class: "formula live" },
        d < dp
          ? `pull = 2 · ${digits(a1, 3)} · ${d.toFixed(3)} = ${digits(-aForce, 3)} N`
          : d < da
            ? `pull = 2 · (${digits(a2, 3)}) · (${d.toFixed(3)} − ${da.toFixed(3)}) = ${digits(-aForce, 3)} N`
            : `The gap is wider than ${da.toFixed(3)} m, so pull = 0 N`,
      ),
    );
  }

  update();
  return { redraw: update };
}
