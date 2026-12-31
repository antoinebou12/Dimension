import { controls, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const N = 112;
const STEP = 0.0125;

export function mount(root, { SmokeLab }) {
  const canvas = stage(root, "The same puff with ordinary transport on the left and covector transport on the right.");
  canvas.style.aspectRatio = "2";
  canvas.style.height = "auto";
  canvas.width = 1120;
  canvas.height = 560;
  const context = canvas.getContext("2d");
  const pixels = new Pixels(N, N);
  const bar = controls(root);
  const strength = bar.slider("Initial speed", { min: 0.3, max: 1, step: 0.1, value: 0.9 }, reset);
  const difference = bar.toggle("Show dye difference on the right", false, draw);
  const pause = bar.toggle("Pause", false);
  bar.button("Start again", reset);
  const numbers = readouts(root, { time: "Elapsed", ordinary: "Peak speed on the left", covector: "Peak speed on the right", gap: "Largest dye difference" });
  let labs = [], steps;

  function reset() {
    for (const lab of labs) lab.free();
    labs = [0, 1].map(() => {
      const lab = new SmokeLab(N, N, 0.02, 0);
      for (const x of [0.91, 1.12, 1.33]) {
        lab.addDye(x, 0.54, 0.24, 1);
        lab.push(x, 0.54, 0.4, 0, strength.value);
      }
      lab.project(100);
      return lab;
    });
    steps = 0;
    draw();
  }

  function draw() {
    const baseline = labs[0].dye();
    let gap = 0;
    const speeds = labs.map((lab, side) => {
      const dye = side ? lab.dye() : baseline;
      pixels.paint((i) => {
        const index = (N - 1 - Math.floor(i / N)) * N + i % N;
        const t = dye[index];
        if (side) {
          const delta = t - baseline[index];
          gap = Math.max(gap, Math.abs(delta));
          if (difference.checked) {
            const a = Math.min(1, 50 * Math.abs(delta));
            return delta > 0 ? [12 + 243 * a, 27 + 110 * a, 48] : [12, 27 + 185 * a, 48 + 205 * a];
          }
        }
        return [12 + 230 * t, 27 + 205 * Math.sqrt(t), 48 + 172 * Math.sqrt(t)];
      }).draw(context, side * 560, 0, 560, 560, { smooth: true });
      return Math.max(...lab.speed()).toFixed(3) + " m/s";
    });
    context.fillStyle = "#7894af";
    context.fillRect(559, 0, 2, 560);
    numbers.set({ time: (steps * STEP).toFixed(2) + " s", ordinary: speeds[0], covector: speeds[1], gap: (100 * gap).toFixed(2) + " %" });
  }

  reset();
  return {
    redraw: draw,
    frame() {
      if (pause.checked || steps >= 640) return;
      labs[0].moveVelocity(STEP);
      labs[1].moveCovector(STEP);
      for (const lab of labs) {
        lab.project(40);
        lab.moveDye(STEP);
      }
      steps++;
      draw();
    },
  };
}
