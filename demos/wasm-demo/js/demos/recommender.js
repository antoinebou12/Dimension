// Hybrid collaborative filtering + content-tag cosine recommender demo.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const MODES = [
  ["user-cf", "User-based CF"],
  ["item-cf", "Item-based CF"],
];

export function mount(root, { recommendJson }) {
  const modePick = choice(root, "Collaborative filtering mode", MODES, "user-cf", () => update());
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "User-item rating heatmap highlighting unrated candidate entries and predicted affinity scores.",
    "wide",
  );
  const say = caption(right);
  const stats = readouts(right, {
    topRec: "Top recommendation",
    pred: "Predicted rating",
    reason: "Why recommended",
  });
  const bar = controls(right);
  const userIdx = bar.select(
    "Target user",
    [
      ["0", "Maya (Physics)"],
      ["1", "Leo (Graphics)"],
      ["2", "Nora (ML)"],
      ["3", "Sam (Systems)"],
      ["4", "Kai (Games)"],
    ],
    "0",
    () => update(),
  );
  const contentW = bar.slider(
    "Content tag blend",
    { min: 0, max: 100, step: 5, value: 30, format: (v) => `${v}%` },
    () => update(),
  );
  const recList = h("div", { style: "display: grid; gap: 0.4rem; margin-top: 0.6rem;" });
  right.append(recList);

  const view = new View(canvas, { flat: true });
  let data = null;

  function update() {
    data = JSON.parse(recommendJson(Number(userIdx.value), modePick.value, contentW.value / 100));
    const top = data.recs[0];
    stats.set({
      topRec: top ? top.title : "all rated",
      pred: top ? `${top.score.toFixed(2)} / 5` : "n/a",
      reason: top ? top.reason : "n/a",
    });
    recList.replaceChildren();
    data.recs.forEach((r) => {
      recList.append(
        h(
          "div",
          { style: "padding: 0.45rem 0.6rem; border: 1px solid var(--border); border-radius: 6px; font-size: 0.84rem;" },
          h("strong", {}, `${r.title} (${r.score.toFixed(2)} / 5)`),
          h("div", { style: "color: var(--muted); font-size: 0.78rem;" }, `${r.reason} | CF ${r.cf.toFixed(1)}, Tag ${r.content.toFixed(1)}`),
        ),
      );
    });
    say("Blank cells (?) are unrated algorithms. The matrix blends neighbor cosine ratings with item tag overlap.");
    draw();
  }

  function draw() {
    if (!data) return;
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const narrow = w < 460;
    const padL = narrow ? 64 : 108;
    const padT = 56;
    const padR = 14;
    const padB = 18;
    const rows = data.users.length;
    const cols = data.items.length;
    const cw = (w - padL - padR) / cols;
    const ch = (ht - padT - padB) / rows;
    const activeRow = Number(userIdx.value);

    c.font = narrow ? "600 9px system-ui, sans-serif" : "600 10px system-ui, sans-serif";
    c.fillStyle = colors.ink;
    c.textAlign = "center";
    data.items.forEach((name, ci) => {
      const short = name === "2D FFT Filter" ? "FFT" : name.split(" ")[0];
      const label = narrow ? short.slice(0, 6) : short;
      c.fillText(label, padL + (ci + 0.5) * cw, padT - 10);
    });

    for (let r = 0; r < rows; r++) {
      c.textAlign = "right";
      c.fillStyle = r === activeRow ? "#2563eb" : colors.ink;
      const uName = narrow ? data.users[r].split(" ")[0] : data.users[r];
      c.fillText(uName, padL - 8, padT + (r + 0.58) * ch);

      for (let col = 0; col < cols; col++) {
        const val = data.ratings[r][col];
        const x = padL + col * cw;
        const y = padT + r * ch;
        if (val > 0) {
          const t = val / 5;
          c.fillStyle = `rgba(37, 99, 235, ${0.18 + 0.65 * t})`;
        } else {
          c.fillStyle = r === activeRow ? "#f59e0b33" : colors.line + "55";
        }
        c.fillRect(x + 2, y + 2, cw - 4, ch - 4);
        if (r === activeRow) {
          c.strokeStyle = val > 0 ? "#2563eb" : "#ea580c";
          c.lineWidth = val > 0 ? 1.5 : 2;
          c.strokeRect(x + 2, y + 2, cw - 4, ch - 4);
        }
        c.textAlign = "center";
        c.fillStyle = val >= 4 ? "#fff" : colors.ink;
        c.font = "600 11px system-ui, sans-serif";
        c.fillText(val > 0 ? String(val) : "?", x + cw * 0.5, y + ch * 0.58);
      }
    }
    c.textAlign = "left";
  }

  update();
  return { redraw: draw, frame() { if (view.dirty) draw(); } };
}
