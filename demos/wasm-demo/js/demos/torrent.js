// BitTorrent swarm demo: piece bitfields, rarest-first bars, tit-for-tat, and hash rejection.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const POLICIES = [
  ["rarest", "Rarest-first"],
  ["sequential", "Sequential"],
];

export function mount(root, { TorrentLab }) {
  const lab = new TorrentLab(6, 12, "rarest");
  let running = true;
  let accum = 0;

  const pick = choice(root, "Piece selection policy", POLICIES, "rarest", (p) => {
    lab.reset(p);
    running = true;
    draw();
  });
  const grid = h("div", { class: "main-side" });
  const left = h("div");
  const right = h("div");
  grid.append(left, right);
  root.append(grid);

  const canvas = stage(
    left,
    "BitTorrent swarm piece bitfield matrix with rarity histogram and valid/rejected chunk status.",
    "wide",
  );
  canvas.style.minHeight = "250px";
  const say = caption(right);
  const stats = readouts(right, {
    round: "Round",
    progress: "Swarm complete",
    valid: "Valid pieces",
    dropped: "Hash rejected",
  });
  const bar = controls(right);
  bar.button("Step round", () => {
    lab.step();
    running = false;
    updateReadouts();
    draw();
  });
  bar.button("Inject corrupt piece", () => {
    lab.injectCorrupt();
    lab.step();
    updateReadouts();
    draw();
  });
  bar.button("Reset swarm", () => {
    lab.reset(pick.value);
    running = true;
    accum = 0;
    updateReadouts();
    draw();
  });

  const view = new View(canvas, { flat: true });
  let state = JSON.parse(lab.stateJson());

  function updateReadouts() {
    state = JSON.parse(lab.stateJson());
    stats.set({
      round: String(state.round),
      progress: `${state.progress.toFixed(1)}%`,
      valid: String(state.valid),
      dropped: String(state.dropped),
    });
  }

  function draw() {
    view.dirty = false;
    const c = view.context;
    const w = view.width;
    const ht = view.height;
    view.clear();

    const narrow = w < 460;
    const padL = narrow ? 48 : 74;
    const padR = 16;
    const padT = 30;
    const rows = state.peers.length;
    const cols = state.pieces;
    const cw = (w - padL - padR) / cols;
    const ch = Math.min(narrow ? 20 : 28, (ht * 0.54 - padT) / rows);

    c.font = narrow ? "600 10px system-ui, sans-serif" : "600 11px system-ui, sans-serif";
    c.fillStyle = colors.ink;
    c.fillText(
      narrow ? "Bitfields (teal = ok, red = bad)" : "Peer piece bitfields (green = verified, red = hash rejected)",
      padL,
      18,
    );

    state.peers.forEach((peer, r) => {
      const y = padT + r * ch;
      c.fillStyle = colors.ink;
      c.font = "600 10px system-ui, sans-serif";
      c.textAlign = "right";
      c.fillText(r === 0 ? "Seed 0" : `Peer ${r}`, padL - 8, y + ch * 0.65);

      peer.bits.forEach((code, col) => {
        const x = padL + col * cw;
        c.fillStyle = code === 1 ? "#0d9488" : code === 2 ? "#ef4444" : colors.line + "88";
        c.fillRect(x + 2, y + 2, cw - 4, ch - 4);
      });
    });

    // Rarity availability histogram at bottom.
    const histTop = padT + rows * ch + 30;
    const histH = Math.max(40, ht - histTop - 22);
    c.textAlign = "left";
    c.fillStyle = colors.ink;
    c.font = "600 11px system-ui, sans-serif";
    c.fillText("Piece availability across swarm", padL, histTop - 10);

    const maxAvail = state.peers.length;
    state.avail.forEach((cnt, col) => {
      const x = padL + col * cw;
      const bh = (cnt / maxAvail) * histH;
      c.fillStyle = "#2563ebcc";
      c.fillRect(x + 3, histTop + histH - bh, cw - 6, bh);
      c.fillStyle = colors["ink-2"];
      c.font = "9.5px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillText(String(cnt), x + cw * 0.5, histTop + histH + 12);
    });
    c.textAlign = "left";
  }

  say("Rarest-first prevents all peers from hoarding piece 0. Click Inject corrupt piece to watch SHA hash checking drop the bad chunk.");
  updateReadouts();
  draw();
  return {
    redraw: draw,
    frame(dt) {
      if (running && state.progress < 100) {
        accum += dt || 1 / 60;
        if (accum > 0.65) {
          accum = 0;
          lab.step();
          updateReadouts();
          draw();
        }
      } else if (view.dirty) {
        draw();
      }
    },
  };
}
