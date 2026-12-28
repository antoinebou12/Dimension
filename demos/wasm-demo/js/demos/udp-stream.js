// Compares UDP independent datagrams against TCP-style ordered delivery with head-of-line blocking.

import { caption, controls, readouts, stage } from "../ui.js";
import { colors, View } from "../view.js";

export function mount(root, wasm) {
  const canvas = stage(root, "Timeline comparing UDP datagrams and TCP ordered delivery");
  const bar = controls(root);
  let loss = 18;
  let jitter = 25;
  let seed = 7;

  bar.slider("Packet loss", { min: 0, max: 50, step: 1, value: loss, format: (v) => `${v}%` }, (v) => { loss = v; draw(); });
  bar.slider("Jitter", { min: 0, max: 60, step: 5, value: jitter, format: (v) => `${v} ms` }, (v) => { jitter = v; draw(); });
  bar.button("New trace", () => { seed += 1; draw(); });

  const out = readouts(root, {
    delivery: "UDP arrived",
    ooo: "Out of order",
    udp95: "UDP p95 latency",
    tcp95: "TCP p95 latency",
  });
  const setNote = caption(root);
  const view = new View(canvas, { flat: true });

  function draw() {
    const raw = wasm.udpSimulate(24, 18.0, loss, jitter, seed);
    const [delivery, ooo, , , udp95, , tcp95] = raw;
    out.set({
      delivery: `${Math.round(delivery * 100)}%`,
      ooo: String(Math.round(ooo)),
      udp95: `${udp95.toFixed(0)} ms`,
      tcp95: `${tcp95.toFixed(0)} ms`,
    });

    const { context: ctx, width: w, height: h } = view;
    const c = colors;
    view.clear();

    const events = [];
    let maxT = 1;
    for (let i = 7; i + 5 < raw.length; i += 6) {
      const ev = {
        seq: raw[i],
        sent: raw[i + 1],
        udpArr: raw[i + 2],
        ooo: raw[i + 3] > 0.5,
        tcpArr: raw[i + 4],
        hol: raw[i + 5],
      };
      events.push(ev);
      maxT = Math.max(maxT, ev.tcpArr + 20, ev.udpArr + 20);
    }

    const left = 56;
    const right = w - 24;
    const span = Math.max(40, right - left);
    const xOf = (t) => left + (t / maxT) * span;
    const laneUdp = h * 0.36;
    const laneTcp = h * 0.74;

    ctx.font = "600 12px system-ui, sans-serif";
    ctx.fillStyle = c.ink;
    ctx.fillText("UDP", 14, laneUdp + 4);
    ctx.fillText("TCP", 14, laneTcp + 4);
    ctx.strokeStyle = c.line;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(left, laneUdp); ctx.lineTo(right, laneUdp);
    ctx.moveTo(left, laneTcp); ctx.lineTo(right, laneTcp);
    ctx.stroke();

    ctx.font = "11px system-ui, sans-serif";
    ctx.fillStyle = c["ink-2"];
    for (let step = 0; step <= 4; step++) {
      const t = (maxT * step) / 4;
      ctx.fillText(`${Math.round(t)} ms`, xOf(t) - 14, h - 10);
    }

    for (const ev of events) {
      const xSent = xOf(ev.sent);
      if (ev.udpArr < 0) {
        ctx.strokeStyle = c.bad;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(xSent - 4, laneUdp - 14); ctx.lineTo(xSent + 4, laneUdp - 6);
        ctx.moveTo(xSent + 4, laneUdp - 14); ctx.lineTo(xSent - 4, laneUdp - 6);
        ctx.stroke();
      } else {
        const xArr = xOf(ev.udpArr);
        ctx.fillStyle = ev.ooo ? c.s2 : c.s1;
        ctx.beginPath();
        ctx.arc(xArr, laneUdp - (ev.seq % 3) * 14 - 8, 5.2, 0, Math.PI * 2);
        ctx.fill();
      }

      const xTcp = xOf(ev.tcpArr);
      const yTcp = laneTcp - (ev.seq % 3) * 14 - 8;
      if (ev.hol > 1) {
        ctx.strokeStyle = c.s2;
        ctx.lineWidth = 3;
        ctx.beginPath();
        ctx.moveTo(xOf(ev.tcpArr - ev.hol), yTcp);
        ctx.lineTo(xTcp, yTcp);
        ctx.stroke();
      }
      ctx.fillStyle = ev.hol > 1 ? c.s2 : c.s3;
      ctx.beginPath();
      ctx.arc(xTcp, yTcp, 5.2, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.font = "11px system-ui, sans-serif";
    ctx.fillStyle = c["ink-2"];
    ctx.fillText("Blue = UDP on time   Orange = out-of-order / HOL wait   Red x = dropped   Green = TCP in order", left, 22);

    const gap = Math.round(tcp95 - udp95);
    setNote(
      gap > 25
        ? `Lost packets froze TCP for ${gap} ms extra at p95, while surviving UDP datagrams arrived right away.`
        : "With little loss, UDP and TCP finish closely. Raise packet loss to trigger head-of-line blocking.",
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
