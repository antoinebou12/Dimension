// Stress and strain of one bar: elastic slope E, plastic flow with hardening,
// live springback proof (predicted sigma_peak / E vs measured recovery), and optional
// sideways 45-degree shear fracture.

import { View, colors, mix } from "../view.js";
import { algorithm, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { clamp } from "../math.js";

const YOUNG = 70e9;
/** The picture goes to this strain and this stress on both sides. */
const [WIDE, HIGH] = [0.02, 420e6];
/** Strain in a second when the hand follows the slider. */
const SPEED = 0.012;
const percent = (x) => `${(100 * x).toFixed(2)} %`;
const mega = (x) => `${Math.round(x / 1e6)} MPa`;

export function mount(root, { BarLab }) {
  const canvas = stage(root, "A curve of the stress in a metal bar against how much it is stretched, and the bar above it");
  const view = new View(canvas, { flat: true });
  legend(root, [["s1", "Way so far"], ["s2", "Limit of the stress"], ["good", "Length at rest"], ["bad", "Shear fracture"]]);
  const bar = controls(root);
  const target = bar.slider("Pull it to", { min: -1.5, max: 1.9, step: 0.05, value: 1.0, format: (v) => `${v.toFixed(2)} %` }, () => (free = false));
  const limit = bar.slider("Yield stress", { min: 50, max: 300, step: 10, value: 150, format: (v) => `${v} MPa` }, () => restart());
  const harder = bar.slider("Hardening", { min: 0, max: 30, step: 2, value: 8, format: (v) => `${v} GPa` }, () => restart());
  const shearOn = bar.toggle("Sideways shear fracture", false, () => {
    if (!shearOn.checked && fractured) restart();
    else view.dirty = true;
  });
  const fractureAt = bar.slider("Fracture strain", { min: 0.8, max: 1.8, step: 0.1, value: 1.3, format: (v) => `${v.toFixed(1)} %` }, () => {
    if (fractured && Math.abs(strain) < fractureAt.value / 100) restart();
    else view.dirty = true;
  });
  bar.button("Pull & release", () => {
    if (fractured) restart();
    target.value = 1.1;
    autoRelease = true;
    free = false;
  });
  bar.button("Let go", () => beginRelease());
  bar.button("New bar", () => restart());

  const numbers = readouts(root, {
    strain: "Stretched by",
    stress: "Stress",
    rest: "At rest at",
    limit: "It flows at",
    springPred: "Springback σ/E",
    springMeas: "Measured back",
    status: "State",
  });
  const say = caption(root);
  const mark = algorithm(root, [
    [0, "stress = E · (strain − strain at rest)", "the elastic part"],
    [0, "*if* stress > limit", "for a push the same with the other sign", "flow"],
    [1, "flow = (stress − limit) / (E + hardening)", "so that both meet", "flow"],
    [1, "strain at rest += flow", "it is longer for ever", "flow"],
    [1, "limit += hardening · flow", "and harder to bend", "flow"],
    [1, "stress −= E · flow", "", "flow"],
    [0, "*if* |strain| ≥ fracture_strain", "45° shear band snaps the bar", "crack"],
  ]);

  let lab, strain, stress, path, free = false, autoRelease = false, flows = false;
  let fractured = false, slipTime = 0;
  let peakStrain = 0, peakStress = 0, hasRelease = false;

  function beginRelease() {
    if (fractured) return;
    if (!free && Math.abs(stress) > 1e6) {
      peakStrain = strain;
      peakStress = stress;
      hasRelease = true;
    }
    autoRelease = false;
    free = true;
  }

  function restart() {
    lab?.free();
    lab = new BarLab([YOUNG, 0.33, 2700, 0.001, limit.value * 1e6, harder.value * 1e9]);
    [strain, stress, path, free, autoRelease, flows] = [0, 0, [[0, 0]], false, false, false];
    [fractured, slipTime, peakStrain, peakStress, hasRelease] = [false, 0, 0, 0, false];
    view.dirty = true;
  }

  function frame() {
    const { width, height } = view;
    const [left, right, top, bottom] = [18, width - 18, 92, height - 16];
    return {
      left, right, top, bottom,
      x: (e) => left + ((e + WIDE) / (2 * WIDE)) * (right - left),
      y: (s) => bottom - ((s + HIGH) / (2 * HIGH)) * (bottom - top),
    };
  }

  function line(points, color, width, dash = []) {
    const c = view.context;
    c.beginPath();
    points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = "round";
    c.setLineDash(dash);
    c.stroke();
    c.setLineDash([]);
  }

  function drawBar(width) {
    const c = view.context;
    const from = 0.16 * width;
    const long = 0.56 * width;
    const midY = 42;
    const end = from + long * (1 + 12 * strain);
    const start = from + long;
    const thin = Math.max(10, 22 * (1 - 6 * strain));
    const half = thin / 2;
    const rest = from + long * (1 + 12 * lab.rest);

    // Wall clamp
    c.fillStyle = colors.ink;
    c.fillRect(from - 9, midY - 22, 9, 44);
    line([[start, midY - 24], [start, midY + 24]], colors.muted, 1, [4, 4]);
    line([[rest, midY - 24], [rest, midY + 24]], colors.good, 2);

    if (!fractured) {
      c.fillStyle = mix(colors.shape, flows ? colors.s2 : colors.shape, 0.7);
      c.fillRect(from, midY - half, end - from, thin);
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.strokeRect(from, midY - half, end - from, thin);
      if (shearOn.checked) {
        const cx = (from + end) * 0.52;
        const glow = clamp(Math.abs(strain) / (fractureAt.value / 100), 0, 1);
        if (glow > 0.45) {
          c.save();
          c.globalAlpha = (glow - 0.45) / 0.55;
          line([[cx - half, midY + half], [cx + half, midY - half]], colors.bad, 2, [4, 3]);
          c.restore();
        }
      }
      if (!free && Math.abs(stress) > 1e6) {
        const push = 28 * (stress / 220e6);
        line([[end, midY], [end + push, midY]], colors.ink, 2.5);
        line([[end + push - 6 * Math.sign(push), midY - 5], [end + push, midY], [end + push - 6 * Math.sign(push), midY + 5]], colors.ink, 2.5);
      }
    } else {
      // Sideways 45-degree shear fracture: two halves slide apart along the diagonal plane.
      const cx = (from + end) * 0.52;
      const slip = Math.min(1, slipTime * 2.2);
      const sx = 18 * slip;
      const sy = -18 * slip;
      const fill = mix(colors.shape, colors.bad, 0.25);

      c.fillStyle = fill;
      c.strokeStyle = colors.ink;
      c.lineWidth = 1;
      // Left fixed piece
      c.beginPath();
      c.moveTo(from, midY - half);
      c.lineTo(cx + half, midY - half);
      c.lineTo(cx - half, midY + half);
      c.lineTo(from, midY + half);
      c.closePath();
      c.fill();
      c.stroke();
      // Right sheared piece sliding sideways along 45-degree band
      c.beginPath();
      c.moveTo(cx + half + sx, midY - half + sy);
      c.lineTo(end + sx, midY - half + sy);
      c.lineTo(end + sx, midY + half + sy);
      c.lineTo(cx - half + sx, midY + half + sy);
      c.closePath();
      c.fill();
      c.stroke();

      // Highlight fracture faces
      line([[cx - half, midY + half], [cx + half, midY - half]], colors.bad, 2.5);
      line([[cx - half + sx, midY + half + sy], [cx + half + sx, midY - half + sy]], colors.bad, 2.5);
      c.fillStyle = colors.bad;
      c.font = "12px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillText("45° shear snap", cx + sx * 0.5, midY - half - 10 + sy * 0.3);
    }
  }

  function draw() {
    const { context: c, width } = view;
    view.clear();
    const { left, right, top, bottom, x, y } = frame();
    c.font = "13px system-ui, sans-serif";
    drawBar(width);

    // Axes, yield limits, and fracture threshold marker
    line([[left, y(0)], [right, y(0)]], colors.line, 1);
    line([[x(0), top], [x(0), bottom]], colors.line, 1);
    c.fillStyle = colors["ink-2"];
    c.textAlign = "left";
    c.fillText("Stress", x(0) + 6, top + 11);
    c.textAlign = "right";
    c.fillText("Stretched", right, y(0) - 6);
    c.textAlign = "left";
    c.fillText("Pressed", left, y(0) - 6);

    for (const side of [-1, 1]) {
      line([[left, y(side * lab.limit)], [right, y(side * lab.limit)]], colors.s2, 1.5, [6, 4]);
    }
    if (shearOn.checked) {
      const fe = fractureAt.value / 100;
      for (const side of [-1, 1]) {
        line([[x(side * fe), top], [x(side * fe), bottom]], colors.bad, 1.25, [4, 4]);
      }
      c.fillStyle = colors.bad;
      c.textAlign = "right";
      c.fillText("fracture", x(fe) - 4, top + 12);
    }

    line(path.map(([e, s]) => [x(e), y(s)]), colors.s1, 2.5);

    // Show predicted elastic springback line from peak unloading point
    if (hasRelease && !fractured) {
      const predRest = peakStrain - peakStress / YOUNG;
      line([[x(peakStrain), y(peakStress)], [x(predRest), y(0)]], colors.good, 1.5, [3, 3]);
    }

    c.beginPath();
    c.arc(x(lab.rest), y(0), 5, 0, 7);
    c.fillStyle = colors.good;
    c.fill();
    c.beginPath();
    c.arc(x(strain), y(stress), 6, 0, 7);
    c.fillStyle = fractured ? colors.bad : colors.s1;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (fractured) {
        const before = slipTime;
        slipTime = Math.min(1, slipTime + dt);
        if (slipTime === before && !view.dirty) return;
        view.dirty = false;
        mark("crack");
        draw();
        numbers.set({
          strain: percent(strain),
          stress: "0 MPa",
          rest: percent(lab.rest),
          limit: mega(lab.limit),
          springPred: "n/a",
          springMeas: "n/a",
          status: "Fractured (45°)",
        });
        say(`The bar crossed ${fractureAt.value.toFixed(1)} % strain and split sideways along a 45° shear band. Stress drops to 0 MPa.`);
        return;
      }

      const goal = free ? lab.rest : target.value / 100;
      const step = clamp(goal - strain, -SPEED * dt, SPEED * dt);
      const before = lab.rest;
      if (step) {
        strain += step;
        if (shearOn.checked && Math.abs(strain) >= fractureAt.value / 100) {
          fractured = true;
          stress = 0;
          path.push([strain, 0]);
          view.dirty = true;
        } else {
          stress = lab.pull(strain);
          path.push([strain, stress]);
          if (path.length > 4000) path.splice(0, 2000);
        }
      }
      if (!fractured && autoRelease && Math.abs(goal - strain) < 1e-5) {
        beginRelease();
      }
      flows = !fractured && lab.rest !== before;
      if (!step && !view.dirty) return;
      view.dirty = false;
      mark(fractured ? "crack" : flows ? "flow" : undefined);
      draw();

      const predBack = hasRelease ? peakStress / YOUNG : stress / YOUNG;
      const measBack = hasRelease ? peakStrain - strain : strain - lab.rest;
      const stateLabel = fractured ? "Fractured (45°)" : flows ? "Plastic flow" : "Elastic";
      numbers.set({
        strain: percent(strain),
        stress: mega(stress),
        rest: percent(lab.rest),
        limit: mega(lab.limit),
        springPred: percent(predBack),
        springMeas: percent(measBack),
        status: stateLabel,
      });

      if (hasRelease && Math.abs(stress) < 1e6 && Math.abs(lab.rest) > 1e-5) {
        const diffPct = Math.abs(predBack - measBack) * 100;
        say(`Springback proof: predicted σ/E = ${percent(predBack)}, measured recovery = ${percent(measBack)} (error ${diffPct.toFixed(3)} %). Permanent set stays at ${percent(lab.rest)}.`);
      } else if (flows) {
        say("The stress is at the limit, so the metal flows. The green mark, its length at rest, moves along.");
      } else {
        say(`The bar is elastic: slope E = ${digits(YOUNG / 1e9, 2)} GPa. Pull past yield and hit Let go to verify springback equals σ / E.`);
      }
    },
  };
}
