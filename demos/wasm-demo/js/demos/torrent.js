// The pieces of each peer in a BitTorrent swarm, round by round.

import { View, colors, fade } from "../view.js";
import { iconButton } from "../icons.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";
import { report } from "../uml.js";

const POLICIES = [
  ["rarest", "Rarest first"],
  ["sequential", "In order"],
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
    "A row for each peer and a column for each piece, with a bar below each column for the number of peers that have it",
    "wide",
  );
  canvas.style.minHeight = "250px";
  legend(left, [["s3", "Right hash"], ["bad", "Wrong hash, thrown away"], ["s1", "Peers that have the piece"]]);
  const say = caption(right);
  const stats = readouts(right, {
    round: "Round",
    progress: "Done",
    valid: "Pieces sent",
    dropped: "Thrown away",
  });
  const bar = controls(right);
  iconButton(bar, "next", "Next round", () => {
    lab.step();
    running = false;
    updateReadouts();
    draw();
  });
  bar.button("Flip a bit", () => {
    lab.injectCorrupt();
    lab.step();
    updateReadouts();
    draw();
  });
  iconButton(bar, "again", "Start again", () => {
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
    const bad = state.peers.some((peer) => peer.bits.includes(2));
    report("torrent", ...(state.round ? ["piece", bad ? "bad" : "good"] : []));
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
      "Pieces of each peer",
      padL,
      18,
    );

    state.peers.forEach((peer, r) => {
      const y = padT + r * ch;
      c.fillStyle = colors.ink;
      c.font = "600 10px system-ui, sans-serif";
      c.textAlign = "right";
      c.fillText(r === 0 ? "Seed" : `Peer ${r}`, padL - 8, y + ch * 0.65);

      peer.bits.forEach((code, col) => {
        const x = padL + col * cw;
        c.fillStyle = code === 1 ? colors.s3 : code === 2 ? colors.bad : fade(colors.shape, 0.25);
        c.fillRect(x + 2, y + 2, cw - 4, ch - 4);
      });
    });

    // Rarity availability histogram at bottom.
    const histTop = padT + rows * ch + 30;
    const histH = Math.max(40, ht - histTop - 22);
    c.textAlign = "left";
    c.fillStyle = colors.ink;
    c.font = "600 11px system-ui, sans-serif";
    c.fillText("How many peers have it", padL, histTop - 10);

    const maxAvail = state.peers.length;
    state.avail.forEach((cnt, col) => {
      const x = padL + col * cw;
      const bh = (cnt / maxAvail) * histH;
      c.fillStyle = colors.s1;
      c.fillRect(x + 3, histTop + histH - bh, cw - 6, bh);
      c.fillStyle = colors["ink-2"];
      c.font = "9.5px system-ui, sans-serif";
      c.textAlign = "center";
      c.fillText(String(cnt), x + cw * 0.5, histTop + histH + 12);
    });
    c.textAlign = "left";
  }

  say("Compare the round at the end for both orders. A flipped bit makes the hash wrong, so the peer throws the piece away.");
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
