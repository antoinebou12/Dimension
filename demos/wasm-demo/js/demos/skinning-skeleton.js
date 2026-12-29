// Unreal-style 5-bone hierarchical skeleton FK rig with PoseDriver twist distribution.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const MODES = [
  ["bf", "Bulge-Free DQS"],
  ["sbs", "Spherical Blend"],
  ["dual", "Dual Quat"],
  ["linear", "Linear (LBS)"],
];

const MODE_COLORS = {
  bf: "#2563eb",
  sbs: "#0d9488",
  dual: "#f97316",
  linear: "#ef4444",
};

export function mount(root, { unrealRigJson }) {
  const modePick = choice(root, "Skinning solver", MODES, "bf", () => draw());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "Five-bone hierarchical arm skeleton with twist driver bone and skinned silhouette envelope.",
    "wide",
  );
  const say = caption(right);
  const stats = readouts(right, {
    bones: "Rig hierarchy",
    twistStep: "Elbow twist jump",
    mode: "Active skinning",
  });
  const bar = controls(right);
  const shoulder = bar.slider("Shoulder bend", { min: -45, max: 55, value: 12, format: (v) => `${v} deg` }, () => update());
  const elbow = bar.slider("Elbow bend", { min: 0, max: 115, value: 48, format: (v) => `${v} deg` }, () => update());
  const twist = bar.slider("Wrist twist", { min: 0, max: 180, value: 120, format: (v) => `${v} deg` }, () => update());
  const share = bar.slider("Twist driver share", { min: 0, max: 100, step: 5, value: 50, format: (v) => `${v}%` }, () => update());
  const lift = bar.slider("Aim lift (Shoulder)", { min: -30, max: 30, value: 6, format: (v) => `${v} deg` }, () => update());

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    data = JSON.parse(
      unrealRigJson(shoulder.value, elbow.value, twist.value, share.value / 100, lift.value),
    );
    stats.set({
      bones: `${data.names.length} bones (FK)`,
      twistStep: `${data.elbow_twist_step_deg.toFixed(1)} deg`,
      mode: MODES.find(([k]) => k === modePick.value)[1],
    });
    say(
      share.value >= 40
        ? "UpperTwist absorbs part of the wrist roll so the elbow seam twists less and avoids candy-wrapper collapse."
        : "With low twist-driver share, almost all twist hits one elbow joint at once, stressing the skin weights.",
    );
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const scale = Math.min(w * 0.38, ht * 0.48);
    const ox = w * 0.48;
    const oy = ht * 0.62;
    const px = (x) => ox + x * scale;
    const py = (y) => oy - y * scale;

    // Subtle background grid.
    c.strokeStyle = colors.line;
    c.lineWidth = 0.8;
    c.beginPath();
    for (let g = -2; g <= 2; g += 0.5) {
      c.moveTo(px(g), 14);
      c.lineTo(px(g), ht - 14);
      c.moveTo(14, py(g));
      c.lineTo(w - 14, py(g));
    }
    c.stroke();

    const mKey = modePick.value;
    const top = data[mKey + "_top"];
    const bot = data[mKey + "_bot"];
    const col = MODE_COLORS[mKey];

    // Draw skinned silhouette envelope.
    c.beginPath();
    top.forEach(([x, y], i) => (i === 0 ? c.moveTo(px(x), py(y)) : c.lineTo(px(x), py(y))));
    for (let i = bot.length - 1; i >= 0; i--) {
      c.lineTo(px(bot[i][0]), py(bot[i][1]));
    }
    c.closePath();
    c.fillStyle = col + "28";
    c.fill();
    c.strokeStyle = col;
    c.lineWidth = 2.2;
    c.stroke();

    // Draw Unreal-style octahedral bone links from FK joint world transforms.
    const joints = data.joints;
    for (let i = 0; i < joints.length - 1; i++) {
      const [ax, ay] = [px(joints[i][0]), py(joints[i][1])];
      const [bx, by] = [px(joints[i + 1][0]), py(joints[i + 1][1])];
      const dx = bx - ax;
      const dy = by - ay;
      const len = Math.hypot(dx, dy) || 1;
      const nx = (-dy / len) * 6.5;
      const ny = (dx / len) * 6.5;
      const mx = ax + dx * 0.22;
      const my = ay + dy * 0.22;

      c.beginPath();
      c.moveTo(ax, ay);
      c.lineTo(mx + nx, my + ny);
      c.lineTo(bx, by);
      c.lineTo(mx - nx, my - ny);
      c.closePath();
      c.fillStyle = i === 1 ? "#0d948855" : "#47556938";
      c.fill();
      c.strokeStyle = i === 1 ? "#0d9488" : colors.ink;
      c.lineWidth = 1.6;
      c.stroke();
    }

    // Joint dots + labels.
    joints.forEach((j, i) => {
      const x = px(j[0]);
      const y = py(j[1]);
      c.beginPath();
      c.arc(x, y, i === 2 ? 5.2 : 4.5, 0, Math.PI * 2);
      c.fillStyle = i === 2 ? "#0d9488" : colors.ink;
      c.fill();
      c.strokeStyle = colors.stage;
      c.lineWidth = 1.4;
      c.stroke();

      c.fillStyle = colors.ink;
      c.font = "600 10.5px system-ui, sans-serif";
      const dy = i % 2 === 0 ? -12 : 18;
      c.textAlign = "center";
      c.fillText(data.names[i], x, y + dy);
    });
    c.textAlign = "left";
    stats.set({ mode: MODES.find(([k]) => k === mKey)[1] });
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
