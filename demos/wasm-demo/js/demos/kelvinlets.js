import { choice, controls, readouts, stage } from "../ui.js";

const NX = 49, NY = 29;
const original = Float32Array.from(Array.from({ length: NX * NY }, (_, i) =>
  [(i % NX - 24) / 16, (Math.floor(i / NX) - 14) / 16, 0]).flat());

export function mount(root, { sculpt }) {
  const brush = choice(root, "Brush", [["grab", "Grab"], ["twist", "Twist"], ["pinch", "Pinch"]], "grab", preview);
  const canvas = stage(root, "Drag across the colored grid to deform it with the selected elastic brush.");
  canvas.style.cssText = "aspect-ratio: 5/3; height: auto; touch-action: none; cursor: crosshair";
  canvas.width = 1200;
  canvas.height = 720;
  const ctx = canvas.getContext("2d");
  const bar = controls(root);
  const radius = bar.slider("Brush radius", { min: 0.1, max: 1, step: 0.05, value: 0.45 }, preview);
  bar.button("Reset", () => {
    start = null;
    points = original;
    draw();
  });
  const numbers = readouts(root, { middle: "Movement of the middle point" });
  let start = null, points = original;

  function draw() {
    ctx.fillStyle = "#102031";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    for (let j = 0; j < NY - 1; j++) {
      for (let i = 0; i < NX - 1; i++) {
        const k = j * NX + i;
        ctx.beginPath();
        for (const p of [k, k + 1, k + NX + 1, k + NX]) {
          ctx.lineTo(600 + 340 * points[3 * p], 360 + 340 * points[3 * p + 1]);
        }
        ctx.closePath();
        const band = Math.hypot(i - 23.5, j - 13.5);
        ctx.fillStyle = band < 7 ? "#ffb96e" : band < 12 ? "#ea795e" : (i + j) % 2 ? "#59b6bd" : "#418fa6";
        ctx.fill();
        ctx.strokeStyle = "#142d43";
        ctx.lineWidth = 1.6;
        ctx.stroke();
      }
    }
    const m = 3 * Math.floor(NX * NY / 2);
    numbers.set({ middle: Math.hypot(points[m], points[m + 1]).toFixed(3) });
  }

  function deform(center, dx, dy) {
    const handle = { grab: [dx, dy, 0], twist: [0, 0, 3 * dx], pinch: [2 * dx, 0, 0] };
    points = sculpt(original, center, radius.value, brush.value, handle[brush.value]);
    draw();
  }

  function preview() {
    start = null;
    deform([0, 0, 0], 0.38, -0.22);
  }

  function place(event) {
    const box = canvas.getBoundingClientRect();
    return [((event.clientX - box.left) / box.width - 0.5) * 1200 / 340,
      ((event.clientY - box.top) / box.height - 0.5) * 720 / 340, 0];
  }
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    start = place(e);
    deform(start, 0, 0);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!start) return;
    const [x, y] = place(e);
    const limit = (v) => Math.max(-0.55, Math.min(0.55, v));
    deform(start, limit(x - start[0]), limit(y - start[1]));
  });
  canvas.addEventListener("lostpointercapture", () => (start = null));
  preview();
  return { redraw: draw };
}
