// The same messages on two lanes: as UDP datagrams, and over a TCP connection that keeps the order.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, cross, groups, place, segment, write } from "../networks.js";

const COUNT = 18;
/** Milliseconds between two messages, as in a phone call. */
const INTERVAL = 20;
/** One step of the player, in milliseconds. */
const TICK = 2;
const [HELLO, WELCOME, MESSAGE, ANSWER] = [0, 1, 2, 3];
/** How long a cross stays where something got lost, in milliseconds. */
const REST = 70;
const SIDE = 14;

export function mount(root, { UdpRace, udpLosses }) {
  const canvas = stage(root, "Two lanes from a sender to a receiver. Messages travel to the right. Below each lane are the messages that the program has got, and at the bottom their age");
  legend(root, [["s1", "Message"], ["s3", "Answer: the number that TCP waits for"], ["s2", "Has arrived, but has to wait"], ["bad", "Lost"]]);
  const steps = player(root, { label: "Time", interval: 0.03, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { udp: "UDP handed over", tcp: "TCP handed over", held: "Held back now", udpAge: "Oldest with UDP", tcpAge: "Oldest with TCP" });
  const lose = h("div", { class: "examples lose", role: "group", "aria-label": "Messages that get lost" }, h("span", {}, "Lose on the way:"));
  const buttons = Array.from({ length: COUNT }, (_, i) => h("button", { type: "button", "aria-label": `Lose message ${i}`, onclick: () => toggle(i) }, String(i)));
  lose.append(...buttons);
  root.append(lose);
  const bar = controls(root);
  const delay = bar.slider("Time for the way", { min: 20, max: 120, step: 5, value: 60, format: (v) => `${v} ms` }, () => run());
  const jitter = bar.slider("Some need longer, up to", { min: 0, max: 60, step: 5, value: 25, format: (v) => `${v} ms` }, () => run());
  bar.button("Losses by chance", () => {
    seed += 1;
    lost = Uint8Array.from(udpLosses(COUNT, 0.15, seed));
    steps.restart();
    run();
  });
  bar.button("Lose nothing", () => {
    lost.fill(0);
    steps.restart();
    run();
  });

  const view = new View(canvas, { flat: true });
  let seed = 3;
  let lost = Uint8Array.from({ length: COUNT }, (_, i) => Number(i === 8));
  let trips = [];
  let messages = [];
  let swaps = 0;
  let end = 1;
  let dirty = true;

  function toggle(i) {
    lost[i] = 1 - lost[i];
    run();
  }

  function run() {
    const race = new UdpRace(INTERVAL, delay.value, jitter.value, lost, 0, seed);
    trips = groups(race.trips(), 7).map(([tcp, cargo, number, again, start, stop, gone]) => ({ tcp, cargo, number, again, start, stop, lost: gone === 1 }));
    messages = groups(race.messages(), 4).map(([made, udp, arrived, ordered]) => ({ made, udp, arrived, ordered }));
    swaps = race.outOfOrder;
    race.free();
    end = Math.max(...messages.map((m) => Math.max(m.udp, m.ordered))) + 30;
    buttons.forEach((button, i) => button.setAttribute("aria-pressed", lost[i] === 1));
    steps.setMax(Math.ceil(end / TICK));
    show();
  }

  const now = () => steps.step * TICK;
  const span = (list) => (list.length > 1 ? `${list[0]} to ${list.at(-1)}` : String(list[0]));

  function show() {
    dirty = true;
    const time = now();
    const got = (key) => messages.filter((m) => m[key] >= 0 && m[key] <= time);
    const oldest = (key) => Math.max(0, ...got(key).map((m) => m[key] - m.made));
    const held = messages.map((m, i) => ({ ...m, i })).filter((m) => m.arrived <= time && m.ordered > time).map((m) => m.i);
    numbers.set({
      udp: `${got("udp").length} of ${COUNT}`,
      tcp: `${got("ordered").length} of ${COUNT}`,
      held: held.length,
      udpAge: `${Math.round(oldest("udp"))} ms`,
      tcpAge: `${Math.round(oldest("ordered"))} ms`,
    });
    say(explain(time, held));
  }

  function explain(time, held) {
    const away = delay.value;
    if (time === 0) return `A program makes one message every ${INTERVAL} ms. Each one goes over both lanes, and has the same luck on both.`;
    if (time < 2 * away) return "UDP just sends. TCP first says hello and waits for a welcome, so its first messages have to wait at the sender.";
    if (steps.step >= Math.ceil(end / TICK)) {
      const missing = messages.filter((m) => m.udp < 0).length;
      const swapped = swaps ? `, and ${swaps} came after a later one` : "";
      return `UDP handed over each message as soon as it came${missing ? `, but ${missing} of them never did` : ""}${swapped}. TCP handed over all ${COUNT} in order, and the oldest was ${Math.round(Math.max(...messages.map((m) => m.ordered - m.made)))} ms old by then.`;
    }
    if (held.length) {
      const missing = messages.findIndex((m) => m.ordered > time);
      const copy = trips.findLast((t) => t.again && t.number === missing && t.start <= time);
      if (copy) return `The same answer “${missing}?” came several times, so TCP sends ${missing} again. Until the copy is there, ${span(held)} must wait.`;
      if (lost[missing]) return `Message ${missing} is lost. TCP holds back ${span(held)}, although ${held.length > 1 ? "they have" : "it has"} arrived. UDP has handed ${held.length > 1 ? "them" : "it"} over long ago.`;
      return `Message ${missing} is slower than ${span(held)}. TCP waits for it, so that the order stays right. UDP hands over what comes.`;
    }
    const gone = trips.findLast((t) => t.lost && t.start + away / 2 <= time && time - t.start < away * 1.6);
    if (gone) return `Message ${gone.number} got lost on both lanes. Neither side knows it yet.`;
    const freed = messages.findLastIndex((m) => m.ordered <= time && time - m.ordered < 60 && m.ordered - m.arrived > 5);
    if (freed >= 0) return `Now the gap is closed, and TCP hands over everything up to ${freed} at once.`;
    return "UDP hands over each message when it comes. TCP answers each one with the number that it waits for next.";
  }

  /** Places from top to bottom. The strips and the bars at the end share their columns. */
  function layout() {
    const width = canvas.clientWidth;
    const wide = width >= 640;
    const lane = { udp: 58, tcp: wide ? 188 : 194 };
    const strip = { udp: 88, tcp: wide ? 246 : 252 };
    const bars = { top: strip.tcp + 82, bottom: strip.tcp + 82 + (wide ? 116 : 100) };
    return { width, wide, lane, strip, bars, left: wide ? 74 : 26, right: width - (wide ? 84 : 26), cell: (width - 2 * SIDE) / COUNT, height: bars.bottom + 26 };
  }

  function fit() {
    canvas.style.height = `${layout().height}px`;
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    const { strip, cell } = layout();
    const i = Math.floor((x - SIDE) / cell);
    if (i >= 0 && i < COUNT && Object.values(strip).some((top) => y > top - 4 && y < top + 30)) toggle(i);
  });

  function drawLane(c, shape, tcp, time) {
    const { left, right, wide } = shape;
    const y = tcp ? shape.lane.tcp : shape.lane.udp;
    const back = y + 26;
    const x = (t, w) => {
      const part = Math.min(1, (time - t.start) / (t.stop - t.start));
      const way = right - left - w - 10;
      return left + w / 2 + 5 + (t.cargo === WELCOME || t.cargo === ANSWER ? 1 - part : part) * way;
    };
    segment(c, left, y, right, y, colors.line, 2);
    if (tcp) segment(c, left, back, right, back, colors.line, 1.5, [3, 5]);
    for (const [at, name] of [[left, "Sender"], [right, "Receiver"]]) {
      box(c, at - 4, y - 15, 8, tcp ? 55 : 30, { fill: colors.muted, radius: 4 });
      if (wide) write(c, name, at + (at === left ? -10 : 10), y, { size: 12, weight: 400, align: at === left ? "right" : "left", color: colors["ink-2"] });
    }
    const waiting = tcp ? messages.filter((m) => m.made < time).length : 0;
    if (tcp && time < 2 * delay.value && waiting) write(c, `${waiting} wait`, wide ? left - 10 : left + 8, wide ? back : back + 14, { size: 12, align: wide ? "right" : "left", color: colors.s2 });
    const size = wide ? [26, 20, 12] : [19, 17, 10.5];
    for (const t of trips) {
      if (t.tcp !== tcp || t.start > time) continue;
      const up = t.cargo === WELCOME || t.cargo === ANSWER;
      const level = up ? back : y;
      if (t.lost) {
        const middle = t.start + 0.55 * (t.stop - t.start);
        if (time > middle) {
          c.globalAlpha = Math.max(0, 1 - (time - middle) / REST);
          cross(c, left + 0.55 * (right - left), level, 7, colors.bad, 3);
          c.globalAlpha = 1;
          continue;
        }
      }
      if (time >= t.stop) continue;
      if (t.cargo === MESSAGE) {
        const px = x(t, size[0]);
        box(c, px - size[0] / 2, level - size[1] / 2, size[0], size[1], { fill: colors.s1, stroke: t.again ? colors.ink : colors.stage, width: t.again ? 2.5 : 1, radius: 4 });
        write(c, String(t.number), px, level + 0.5, { size: size[2], color: "#ffffff" });
      } else {
        const text = t.cargo === HELLO ? "Hello" : t.cargo === WELCOME ? "Welcome" : `${t.number}?`;
        const w = t.cargo === ANSWER ? size[0] + 2 : 58;
        const px = x(t, w);
        box(c, px - w / 2, level - 8, w, 16, { fill: colors.stage, stroke: colors.s3, width: 1.5, radius: 8 });
        write(c, text, px, level + 0.5, { size: t.cargo === ANSWER ? size[2] - 0.5 : 12, color: colors.ink });
      }
    }
  }

  function drawStrip(c, { cell, strip, wide }, tcp, time) {
    const top = tcp ? strip.tcp : strip.udp;
    messages.forEach((m, i) => {
      const x = SIDE + i * cell + 1.5;
      const w = cell - 3;
      const done = tcp ? m.ordered <= time : m.udp >= 0 && m.udp <= time;
      const held = tcp && !done && m.arrived <= time;
      const missing = trips.some((t) => t.tcp === tcp && t.number === i && t.lost && t.start + 0.55 * (t.stop - t.start) <= time) && !done && !held;
      const fill = done ? colors.s1 : held ? colors.s2 : fade(colors.shape, 0.3);
      box(c, x, top, w, 24, { fill, stroke: missing ? colors.bad : undefined, width: 2, radius: 4 });
      write(c, String(i), x + w / 2, top + 12.5, { size: wide ? 13 : 10.5, color: done || held ? "#ffffff" : missing ? colors.bad : colors.muted });
    });
  }

  function drawBars(c, { cell, bars, width }, time) {
    const age = (m) => Math.max(m.udp - m.made, m.ordered - m.made);
    const most = Math.max(100, ...messages.map(age));
    const y = (ms) => bars.bottom - (ms / most) * (bars.bottom - bars.top);
    for (let ms = 0; ms <= most; ms += 100) {
      segment(c, SIDE, y(ms), width - SIDE, y(ms), colors.line, 1);
      if (ms) write(c, `${ms} ms`, width - SIDE, y(ms) - 8, { size: 11, align: "right", weight: 400, color: colors.muted, halo: true });
    }
    const w = Math.min(16, 0.38 * cell);
    messages.forEach((m, i) => {
      const middle = SIDE + (i + 0.5) * cell;
      const column = (x, from, to, fill) => box(c, x, y(to), w, y(from) - y(to), { fill, radius: 2 });
      if (m.udp >= 0 && m.udp <= time) column(middle - w - 0.5, 0, m.udp - m.made, colors.s1);
      else if (m.udp < 0 && m.made + delay.value / 2 <= time) cross(c, middle - w / 2 - 0.5, y(0) - 6, 3.5, colors.bad, 2);
      if (m.arrived <= time) {
        column(middle + 0.5, 0, m.arrived - m.made, fade(colors.s1, 0.45));
        const until = Math.min(time, m.ordered);
        if (until > m.arrived) column(middle + 0.5, m.arrived - m.made, until - m.made, colors.s2);
      }
      write(c, String(i), middle, bars.bottom + 13, { size: cell > 24 ? 12 : 10.5, weight: 400, color: colors["ink-2"] });
    });
  }

  function draw() {
    const c = view.context;
    const shape = layout();
    const { lane, strip, bars, width, wide } = shape;
    const time = now();
    view.clear();
    const title = (text, more, y) => {
      write(c, text, SIDE, y, { size: 15, align: "left" });
      const start = SIDE + c.measureText(text).width + 10;
      write(c, more, start, y, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    };
    title("UDP", wide ? "sends each message once, and hands over what comes" : "hands over what comes", lane.udp - 38);
    title("TCP", wide ? "keeps the order, and sends lost messages again" : "keeps the order", lane.tcp - 38);
    write(c, `${Math.round(time)} ms`, width - SIDE, lane.udp - 38, { size: 13, align: "right" });
    drawLane(c, shape, 0, time);
    drawLane(c, shape, 1, time);
    drawStrip(c, shape, 0, time);
    drawStrip(c, shape, 1, time);
    write(c, wide ? "How old is each message when the program gets it? Left bar: UDP, right bar: TCP" : "Age when handed over (left UDP, right TCP)", SIDE, bars.top - 26, { size: wide ? 13 : 12, align: "left", weight: 400, color: colors["ink-2"] });
    drawBars(c, shape, time);
  }

  run();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
