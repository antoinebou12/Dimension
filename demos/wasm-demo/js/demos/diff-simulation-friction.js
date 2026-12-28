// Differentiable friction + bumper restitution: optimize launch speed or recover (mu, e).

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const WALL_X = 7.0;
const TRACK_MAX = 8.4;

export function mount(root, { frictionSlidePath, optimizeFrictionShot, identifyFrictionParams }) {
  const mode = choice(root, "Optimization task", [
    ["shot", "Aim shot (optimize v₀)"],
    ["id", "Identify (μ, e) from stops"],
  ], "shot", () => recompute());

  const canvas = stage(root, "Track with sliding puck bouncing off a bumper wall under friction, plus optimization loss curve");
  const view = new View(canvas, { flat: true });
  legend(root, [["s1", "Current trajectory"], ["good", "Target / truth"], ["s2", "Initial guess"]]);

  const bar = controls(root);
  const muSlider = bar.slider("Friction μ", { min: 0.1, max: 0.9, step: 0.05, value: 0.35, format: (v) => v.toFixed(2) }, () => recompute());
  const eSlider = bar.slider("Restitution e", { min: 0.2, max: 0.9, step: 0.05, value: 0.65, format: (v) => v.toFixed(2) }, () => recompute());
  const slopeSlider = bar.slider("Slope", { min: -6, max: 6, step: 1, value: 0, format: (v) => `${v}°` }, () => recompute());
  const targetSlider = bar.slider("Target x", { min: 1.5, max: 6.2, step: 0.1, value: 4.4, format: (v) => `${v.toFixed(1)} m` }, () => recompute());
  const itersSlider = bar.slider("Iterations", { min: 1, max: 40, step: 1, value: 25, format: (v) => `${v}` }, () => {
    curIter = Math.min(curIter, itersSlider.value - 1);
    recompute();
  });
  bar.button("Replay", () => {
    curIter = 0;
    timer = 0;
    view.dirty = true;
  });

  const stats = readouts(root, {
    step: "Iteration",
    p1: "v₀ / μ guess",
    p2: "x end / e guess",
    loss: "Loss / RMSE",
  });
  const say = caption(root);

  let steps = [];
  let startPath = [];
  let bestPath = [];
  let truePath = [];
  let curIter = 0;
  let timer = 0;

  function toPairs(flat) {
    const out = [];
    for (let i = 0; i + 1 < flat.length; i += 2) out.push([flat[i], flat[i + 1]]);
    return out;
  }

  function toTriples(flat) {
    const out = [];
    for (let i = 0; i + 2 < flat.length; i += 3) out.push([flat[i], flat[i + 1], flat[i + 2]]);
    return out;
  }

  function recompute() {
    const mu = muSlider.value;
    const e = eSlider.value;
    const slope = slopeSlider.value;
    const iters = itersSlider.value;
    if (mode.value === "shot") {
      const target = targetSlider.value;
      const startV0 = 2.6;
      steps = toTriples(optimizeFrictionShot(startV0, mu, e, slope, WALL_X, target, iters));
      startPath = toPairs(frictionSlidePath(startV0, mu, e, slope, WALL_X));
      const last = steps[steps.length - 1] || [startV0, 0, 0];
      bestPath = toPairs(frictionSlidePath(last[0], mu, e, slope, WALL_X));
      truePath = [];
    } else {
      const startMu = 0.72;
      const startE = 0.30;
      steps = toTriples(identifyFrictionParams(startMu, startE, mu, e, slope, WALL_X, iters));
      const probeV = 9.0;
      startPath = toPairs(frictionSlidePath(probeV, startMu, startE, slope, WALL_X));
      truePath = toPairs(frictionSlidePath(probeV, mu, e, slope, WALL_X));
      const last = steps[steps.length - 1] || [startMu, startE, 0];
      bestPath = toPairs(frictionSlidePath(probeV, last[0], last[1], slope, WALL_X));
    }
    curIter = Math.max(0, steps.length - 1);
    view.dirty = true;
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const pad = 26;
    const splitY = Math.round(height * 0.56);

    // Top panel: track and puck space-time trajectory (x across, t down/up or track strip)
    const tx0 = pad;
    const tx1 = width - pad;
    const mapX = (x) => tx0 + (x / TRACK_MAX) * (tx1 - tx0);
    const trackY = splitY - 26;
    const slopeRad = (slopeSlider.value * Math.PI) / 180;
    const dyTrack = (x) => -Math.tan(slopeRad) * (x - WALL_X * 0.5) * 6;

    // Ground track
    c.strokeStyle = colors.ink;
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(mapX(0), trackY + dyTrack(0));
    c.lineTo(mapX(WALL_X), trackY + dyTrack(WALL_X));
    c.stroke();

    // Bumper wall at WALL_X
    const wx = mapX(WALL_X);
    const wy = trackY + dyTrack(WALL_X);
    c.fillStyle = fade(colors.s2, 0.25);
    c.fillRect(wx, wy - 44, 14, 52);
    c.strokeStyle = colors.s2;
    c.lineWidth = 2;
    c.strokeRect(wx, wy - 44, 14, 52);
    c.fillStyle = colors["ink-2"];
    c.font = "12px system-ui, sans-serif";
    c.textAlign = "center";
    c.fillText("bumper", wx + 7, wy - 50);

    // Space-time traces (time goes upward from track)
    const drawTrace = (path, color, dash = [], lw = 2) => {
      if (!path.length) return;
      c.save();
      c.strokeStyle = color;
      c.lineWidth = lw;
      c.setLineDash(dash);
      c.beginPath();
      path.forEach(([x], i) => {
        const py = trackY - 12 - (i / Math.max(1, path.length - 1)) * (trackY - 34);
        if (i === 0) c.moveTo(mapX(x), py);
        else c.lineTo(mapX(x), py);
      });
      c.stroke();
      c.restore();
    };
    drawTrace(startPath, fade(colors.s2, 0.7), [5, 4], 1.75);
    if (truePath.length) drawTrace(truePath, fade(colors.good, 0.85), [3, 3], 2);

    const cur = steps[curIter] || [0, 0, 0];
    const activePath = mode.value === "shot"
      ? toPairs(frictionSlidePath(cur[0], muSlider.value, eSlider.value, slopeSlider.value, WALL_X))
      : toPairs(frictionSlidePath(9.0, cur[0], cur[1], slopeSlider.value, WALL_X));
    drawTrace(activePath, colors.s1, [], 2.5);

    // Target or truth stop marker
    const endX = activePath.length ? activePath[activePath.length - 1][0] : 0;
    const goalX = mode.value === "shot"
      ? targetSlider.value
      : (truePath.length ? truePath[truePath.length - 1][0] : targetSlider.value);
    c.fillStyle = colors.good;
    c.beginPath();
    c.arc(mapX(goalX), trackY + dyTrack(goalX) - 7, 6, 0, Math.PI * 2);
    c.fill();
    c.fillStyle = colors.s1;
    c.beginPath();
    c.arc(mapX(endX), trackY + dyTrack(endX) - 7, 6, 0, Math.PI * 2);
    c.fill();

    // Label top panel
    c.fillStyle = colors["ink-2"];
    c.textAlign = "left";
    c.fillText("Position x(t) rising in time (m)", tx0, 18);

    // Bottom panel: convergence curve (loss / RMSE vs iteration)
    const py0 = splitY + 18;
    const py1 = height - 22;
    c.strokeStyle = colors.line;
    c.lineWidth = 1;
    c.strokeRect(tx0, py0, tx1 - tx0, py1 - py0);

    const maxLoss = Math.max(1e-4, ...steps.map((s) => s[2]));
    c.strokeStyle = colors.s1;
    c.lineWidth = 2;
    c.beginPath();
    steps.forEach((s, i) => {
      const x = tx0 + (i / Math.max(1, steps.length - 1)) * (tx1 - tx0);
      const y = py1 - (s[2] / maxLoss) * (py1 - py0 - 24) - 6;
      if (i === 0) c.moveTo(x, y);
      else c.lineTo(x, y);
    });
    c.stroke();

    const cx = tx0 + (curIter / Math.max(1, steps.length - 1)) * (tx1 - tx0);
    const cy = py1 - (cur[2] / maxLoss) * (py1 - py0 - 24) - 6;
    c.fillStyle = colors.s1;
    c.beginPath();
    c.arc(cx, cy, 4.5, 0, Math.PI * 2);
    c.fill();

    c.fillStyle = colors["ink-2"];
    c.textAlign = "left";
    c.fillText(mode.value === "shot" ? "Landing error loss" : "Parameter ID RMSE (m)", tx0 + 6, py0 + 14);
    c.textAlign = "right";
    c.fillText(`iter ${curIter + 1} / ${steps.length}`, tx1 - 6, py0 + 14);

    if (mode.value === "shot") {
      stats.set({
        step: `${curIter + 1}/${steps.length}`,
        p1: `v₀ = ${digits(cur[0], 3)} m/s`,
        p2: `x = ${digits(cur[1], 3)} m`,
        loss: `${digits(cur[2], 3)}`,
      });
      say(`Reverse-mode autodiff tunes launch speed v₀ from 2.60 m/s to ${cur[0].toFixed(2)} m/s so the puck stops at x = ${cur[1].toFixed(2)} m (target ${targetSlider.value.toFixed(2)} m).`);
    } else {
      stats.set({
        step: `${curIter + 1}/${steps.length}`,
        p1: `μ = ${cur[0].toFixed(3)} (true ${muSlider.value.toFixed(2)})`,
        p2: `e = ${cur[1].toFixed(3)} (true ${eSlider.value.toFixed(2)})`,
        loss: `${cur[2].toFixed(4)} m`,
      });
      say(`From observed trajectory checkpoints, forward-mode Gauss-Newton recovers μ = ${cur[0].toFixed(3)} (true ${muSlider.value.toFixed(2)}) and e = ${cur[1].toFixed(3)} (true ${eSlider.value.toFixed(2)}).`);
    }
  }

  recompute();
  return {
    redraw: draw,
    frame(dt) {
      let advanced = false;
      if (curIter < steps.length - 1) {
        timer += dt;
        if (timer >= 0.08) {
          timer = 0;
          curIter += 1;
          advanced = true;
        }
      }
      if (!advanced && !view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
