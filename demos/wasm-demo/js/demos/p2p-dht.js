// Interactive P2P overlay: Kademlia XOR DHT routing and randomized gossip broadcast.

import { caption, choice, controls, readouts, stage } from "../ui.js";
import { colors, View } from "../view.js";

export function mount(root, wasm) {
  let mode = "dht";
  let peerCount = 20;
  let fanout = 2;
  let loss = 0;
  let targetIdx = 13;
  let seed = 42;

  choice(root, "Protocol", [["dht", "Kademlia DHT"], ["gossip", "Gossip"]], mode, (v) => { mode = v; draw(); });
  const canvas = stage(root, "Peer-to-peer ring overlay showing DHT hops or gossip waves");
  const bar = controls(root);
  bar.slider("Peers", { min: 8, max: 32, step: 2, value: peerCount }, (v) => { peerCount = v; targetIdx = targetIdx % peerCount; draw(); });
  bar.slider("Fanout / k", { min: 1, max: 5, step: 1, value: fanout }, (v) => { fanout = v; draw(); });
  bar.slider("Loss", { min: 0, max: 60, step: 5, value: loss, format: (v) => `${v}%` }, (v) => { loss = v; draw(); });
  bar.button("Shuffle ring", () => { seed += 1; draw(); });

  const out = readouts(root, {
    metric1: "Hops / Rounds",
    metric2: "Result",
    metric3: "Messages / Dist",
  });
  const setNote = caption(root);
  const view = new View(canvas, { flat: true });

  canvas.addEventListener("click", (e) => {
    if (mode !== "dht") return;
    const rect = canvas.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const cx = rect.width * 0.5;
    const cy = rect.height * 0.5;
    const r = Math.min(rect.width, rect.height) * 0.36;
    let best = targetIdx;
    let bestD = Infinity;
    for (let i = 0; i < peerCount; i++) {
      const a = (i / peerCount) * Math.PI * 2 - Math.PI * 0.5;
      const d = Math.hypot(px - (cx + Math.cos(a) * r), py - (cy + Math.sin(a) * r));
      if (d < bestD) { bestD = d; best = i; }
    }
    targetIdx = best;
    draw();
  });

  function draw() {
    const { context: ctx, width: w, height: h } = view;
    const c = colors;
    view.clear();

    const cx = w * 0.5;
    const cy = h * 0.5;
    const radius = Math.min(w, h) * 0.36;
    const posOf = (i, n) => {
      const a = (i / n) * Math.PI * 2 - Math.PI * 0.5;
      return [cx + Math.cos(a) * radius, cy + Math.sin(a) * radius];
    };

    if (mode === "dht") {
      const targetSeed = wasm.p2pDhtLookup(peerCount, fanout, 0, 0, seed);
      const n = targetSeed[0];
      const ids = [];
      for (let i = 0; i < n; i++) ids.push(targetSeed[3 + i]);
      const targetId = ids[targetIdx % n];
      const data = wasm.p2pDhtLookup(peerCount, fanout, 0, targetId, seed);
      const hopCount = data[1];
      const found = data[2] > 0.5;
      const hops = [];
      const base = 3 + n;
      for (let i = 0; i < hopCount; i++) {
        hops.push({ idx: data[base + i * 3], id: data[base + i * 3 + 1], dist: data[base + i * 3 + 2] });
      }

      ctx.strokeStyle = c.line;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.arc(cx, cy, radius, 0, Math.PI * 2);
      ctx.stroke();

      ctx.strokeStyle = c.s2;
      ctx.lineWidth = 2.6;
      for (let i = 0; i + 1 < hops.length; i++) {
        const [x1, y1] = posOf(hops[i].idx, n);
        const [x2, y2] = posOf(hops[i + 1].idx, n);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }

      const visited = new Set(hops.map((hp) => hp.idx));
      ctx.font = "10px ui-monospace, monospace";
      ctx.textAlign = "center";
      for (let i = 0; i < n; i++) {
        const [x, y] = posOf(i, n);
        const isStart = i === 0;
        const isTarget = i === targetIdx % n;
        ctx.fillStyle = isTarget ? c.s3 : (isStart ? c.s1 : (visited.has(i) ? c.s2 : c.shape));
        ctx.beginPath();
        ctx.arc(x, y, isTarget || isStart ? 9 : 6.5, 0, Math.PI * 2);
        ctx.fill();
        if (n <= 24) {
          ctx.fillStyle = c["ink-2"];
          ctx.fillText(ids[i].toString(16).padStart(4, "0"), x, y - 12);
        }
      }
      ctx.textAlign = "start";

      out.set({
        metric1: `${hops.length - 1} hops`,
        metric2: found ? "Exact match" : "Closest peer",
        metric3: `XOR start ${hops[0]?.dist ?? 0}`,
      });
      setNote("Click any peer on the ring to route to its 16-bit ID from peer 0. Every orange hop strictly shrinks the XOR distance.");
    } else {
      const data = wasm.p2pGossip(peerCount, fanout, loss, seed);
      const n = data[0];
      const rounds = data[1];
      const messages = data[2];
      const edgeCount = data[3];
      const reached = data.slice(4, 4 + n);
      const edgeStart = 4 + n + rounds;

      ctx.strokeStyle = c.line;
      ctx.lineWidth = 1;
      for (let i = 0; i < edgeCount; i++) {
        const u = data[edgeStart + i * 2];
        const v = data[edgeStart + i * 2 + 1];
        const [x1, y1] = posOf(u, n);
        const [x2, y2] = posOf(v, n);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }

      const palette = [c.s1, c.s3, c.s2, "#8b5cf6", "#ec4899", "#eab308"];
      let covered = 0;
      ctx.font = "600 10px system-ui, sans-serif";
      ctx.textAlign = "center";
      for (let i = 0; i < n; i++) {
        const [x, y] = posOf(i, n);
        const r = reached[i];
        if (r >= 0) covered += 1;
        ctx.fillStyle = r < 0 ? c.shape : palette[Math.min(Math.round(r), palette.length - 1)];
        ctx.beginPath();
        ctx.arc(x, y, i === 0 ? 10 : 8, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = "#fff";
        ctx.fillText(r < 0 ? "?" : String(Math.round(r)), x, y + 3.5);
      }
      ctx.textAlign = "start";

      out.set({
        metric1: `${rounds - 1} rounds`,
        metric2: `${covered} / ${n} peers`,
        metric3: `${messages} msgs`,
      });
      setNote("Each node number shows the gossip round that first delivered the message. Raise fanout or lower loss to reach every peer faster.");
    }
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
