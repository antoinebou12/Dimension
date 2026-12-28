// Step-by-step STUN discovery, simultaneous UDP hole punching, and TURN relay fallback.

import { caption, choice, controls, readouts, stage } from "../ui.js";
import { colors, View } from "../view.js";

const NAT_OPTIONS = [
  ["full-cone", "Full Cone"],
  ["restricted", "Restricted"],
  ["symmetric", "Symmetric"],
];

export function mount(root, wasm) {
  let natA = "restricted";
  let natB = "restricted";
  let stepIdx = 6;

  choice(root, "Peer A NAT", NAT_OPTIONS, natA, (v) => { natA = v; draw(); });
  choice(root, "Peer B NAT", NAT_OPTIONS, natB, (v) => { natB = v; draw(); });
  const canvas = stage(root, "NAT hole punching sequence diagram");
  const bar = controls(root);
  bar.slider("Step", { min: 1, max: 6, step: 1, value: stepIdx }, (v) => { stepIdx = v; draw(); });

  const out = readouts(root, {
    path: "Connection path",
    steps: "Messages shown",
  });
  const setNote = caption(root);
  const view = new View(canvas, { flat: true });

  function draw() {
    const data = JSON.parse(wasm.natHolePunch(natA, natB));
    const shown = data.steps.slice(0, stepIdx);
    out.set({
      path: data.direct ? "Direct P2P (UDP)" : "Relayed via TURN",
      steps: `${shown.length} / ${data.steps.length}`,
    });

    const { context: ctx, width: w, height: h } = view;
    const c = colors;
    view.clear();

    const actors = {
      "Peer A": w * 0.14,
      STUN: w * 0.42,
      TURN: w * 0.62,
      "Peer B": w * 0.86,
    };

    ctx.font = "600 12px system-ui, sans-serif";
    ctx.textAlign = "center";
    for (const [name, x] of Object.entries(actors)) {
      ctx.fillStyle = name.startsWith("Peer") ? c.s1 : c.ink;
      ctx.fillRect(x - 34, 14, 68, 26);
      ctx.fillStyle = c.stage;
      ctx.fillText(name, x, 31);
      ctx.strokeStyle = c.line;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.moveTo(x, 42);
      ctx.lineTo(x, h - 18);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    const rowH = (h - 78) / Math.max(data.steps.length, 1);
    ctx.font = "11px system-ui, sans-serif";
    for (let i = 0; i < shown.length; i++) {
      const s = shown[i];
      const y = 66 + i * rowH;
      const x1 = actors[s.actor];
      const x2 = actors[s.target];
      const col = s.ok ? (s.target === "TURN" ? c.s2 : c.s3) : c.bad;
      ctx.strokeStyle = col;
      ctx.fillStyle = col;
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      ctx.moveTo(x1, y);
      ctx.lineTo(x2, y);
      ctx.stroke();

      const dir = x2 > x1 ? 1 : -1;
      ctx.beginPath();
      ctx.moveTo(x2, y);
      ctx.lineTo(x2 - dir * 8, y - 5);
      ctx.lineTo(x2 - dir * 8, y + 5);
      ctx.closePath();
      ctx.fill();

      ctx.fillStyle = c.ink;
      ctx.fillText(s.label, (x1 + x2) * 0.5, y - 8);
    }
    ctx.textAlign = "start";

    setNote(
      data.direct
        ? "Both NAT routers accepted the simultaneous UDP punch, opening a direct low-latency tunnel between Peer A and Peer B."
        : "A symmetric NAT assigned a new unpredictable port per destination, so direct UDP packets were dropped and traffic relayed through TURN.",
    );
  }

  draw();
  view.dirty = false;
  return {
    redraw: draw,
    frame() {
      if (view.dirty) {
        view.dirty = false;
        draw();
      }
    },
  };
}
