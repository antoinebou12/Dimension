// The way of a sun ray through the air, and what is left of its colors at the ground.

import { lineChart } from "../chart.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { View, colors, fade } from "../view.js";

const EARTH = 6360;
/** Most of the air is below this height in kilometers. */
const AIR = 40;
/** The earth is drawn smaller than it is, or the air would be a thin line. */
const DRAWN = 420;
const NAMES = [["Red", "bad"], ["Green", "good"], ["Blue", "s1"]];

/** Kilometers through the air for a sun at this height in degrees. */
function way(degrees) {
  const up = Math.sin((degrees * Math.PI) / 180);
  const top = EARTH + AIR;
  return Math.sqrt(EARTH * EARTH * (up * up - 1) + top * top) - EARTH * up;
}

export function mount(root, { sunColor }) {
  const canvas = stage(root, "The curved ground with the air above it, and a ray from the sun to a person.");
  canvas.style.cursor = "grab";
  const say = caption(root);
  const row = controls(root);
  const height = row.slider("Height of the sun", { min: 0, max: 90, value: 4, format: (v) => `${v}°` }, () => change());
  const haze = row.slider("Haze", { min: 0, max: 60, value: 4, format: (v) => `${(v / 1000).toFixed(3)} per km` }, () => change());
  const out = readouts(root, { way: "Way through the air", color: "What arrives" });
  const chart = lineChart(root, { title: "Share of the sunlight that arrives", x: "Height of the sun in degrees", y: "Share", height: 190 });
  const view = new View(canvas, { flat: true });
  let arrived = [1, 1, 1];

  function change() {
    arrived = sunColor(height.value, haze.value / 1000);
    const points = Array.from({ length: 46 }, (_, i) => [2 * i, sunColor(2 * i, haze.value / 1000)]);
    chart.update({
      series: NAMES.map(([name, color], k) => ({ name, color, points: points.map(([x, v]) => [x, v[k]]) })),
      marker: height.value,
    });
    const long = way(height.value);
    out.set({ way: `${Math.round(long)} km`, color: arrived.map((v) => `${Math.round(100 * v)} %`).join(" · ") });
    say(`The ray crosses ${(long / AIR).toFixed(1)} times as much air as from straight above. ${arrived[2] < 0.15 ? "Almost all blue is gone, so the sun looks orange or red." : "Enough blue is left, so the sun looks white."}`);
    view.dirty = true;
  }

  /** The strongest color becomes 255. */
  function tint(light, alpha = 1) {
    const most = Math.max(...light, 1e-6);
    return `rgba(${light.map((v) => Math.round(255 * Math.min(1, v / most) ** 0.45)).join(", ")}, ${alpha})`;
  }

  function draw() {
    const c = view.context;
    const { width, height: tall } = view;
    view.clear();
    c.fillStyle = "#070a14";
    c.fillRect(0, 0, width, tall);
    const scale = Math.min(width / 260, tall / 125);
    const [x, y] = [width * 0.36, tall * 0.8];
    const middle = y + DRAWN * scale;
    for (let i = 24; i > 0; i--) {
      c.beginPath();
      c.arc(x, middle, (DRAWN + (AIR * i) / 24) * scale, 0, 7);
      c.fillStyle = `rgba(90, 150, 255, ${0.075 * (1 - i / 25)})`;
      c.fill();
    }
    c.beginPath();
    c.arc(x, middle, DRAWN * scale, 0, 7);
    c.fillStyle = "#33452c";
    c.fill();

    const angle = (height.value * Math.PI) / 180;
    const [dx, dy] = [Math.cos(angle), -Math.sin(angle)];
    const top = DRAWN + AIR;
    const long = Math.sqrt(DRAWN * DRAWN * (dy * dy - 1) + top * top) + DRAWN * dy;
    // From the edge of the air, the ray loses more and more of its blue.
    const steps = 40;
    c.lineCap = "round";
    c.lineWidth = 5;
    for (let i = 0; i < steps; i++) {
      const [a, b] = [i, i + 1].map((k) => long * (1 - k / steps) * scale);
      c.beginPath();
      c.moveTo(x + dx * a, y + dy * a);
      c.lineTo(x + dx * b, y + dy * b);
      c.strokeStyle = tint(arrived.map((v) => Math.max(v, 1e-4) ** ((i + 0.5) / steps) ** 2));
      c.stroke();
    }
    c.beginPath();
    c.moveTo(x + dx * long * scale, y + dy * long * scale);
    c.lineTo(x + dx * 2 * width, y + dy * 2 * width);
    c.strokeStyle = "#ffffff";
    c.stroke();

    c.fillStyle = "#ffffff";
    c.beginPath();
    c.arc(x, y - 13, 4, 0, 7);
    c.fill();
    c.fillRect(x - 2.5, y - 9, 5, 10);
    c.font = "13px system-ui, sans-serif";
    c.fillStyle = fade("#ffffff", 0.8);
    c.textAlign = "left";
    c.fillText("Air", 12, middle - Math.sqrt(Math.max(0, ((DRAWN + 14) * scale) ** 2 - (x - 12) ** 2)));
    c.fillText("Ground", 12, tall - 12);
  }

  const turn = (e) => {
    const box = canvas.getBoundingClientRect();
    const [dx, dy] = [e.clientX - box.left - view.width * 0.36, view.height * 0.8 - (e.clientY - box.top)];
    height.value = Math.max(0, Math.min(90, (Math.atan2(dy, dx) * 180) / Math.PI));
    change();
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    turn(e);
  });
  canvas.addEventListener("pointermove", (e) => canvas.hasPointerCapture(e.pointerId) && turn(e));

  change();
  return {
    redraw: () => (view.dirty = true),
    frame() {
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
