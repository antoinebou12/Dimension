// News that spreads from peer to peer, round by round, while some peers have left.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { cross, disc, groups, place, segment, write } from "../networks.js";

const CONTACTS = 8;
/** After this many rounds, the rest will never hear it. */
const LONGEST = 40;
const [NEW, KNOWN, GONE, LOST] = [0, 1, 2, 3];
/** Seconds that the messages of a round fly. */
const FLIGHT = 0.9;

export function mount(root, { GossipPeers }) {
  const canvas = stage(root, "Peers spread over a disc. Those that know the news are filled, and messages fly between them. Next to it, a curve shows how many know it after each round");
  legend(root, [["s1", "Knows the news, since this round"], ["s2", "Has just heard it"], ["shape", "Has not heard it"], ["bad", "Has left, or a message got lost"]]);
  const steps = player(root, { label: "Round", interval: FLIGHT + 0.7, onChange: () => show() });
  const say = caption(root);
  const numbers = readouts(root, { informed: "Know the news", messages: "Messages so far", wasted: "Of them for nothing", rounds: "Rounds until the end" });
  const bar = controls(root);
  const count = bar.slider("Peers", { min: 8, max: 200, step: 4, value: 80 }, () => {
    gone = new Set();
    run();
  });
  const fanout = bar.slider("Each one tells", { min: 1, max: 5, value: 2, format: (v) => `${v} per round` }, () => run());
  const loss = bar.slider("Lost on the way", { min: 0, max: 60, step: 5, value: 0, format: (v) => `${v}%` }, () => run());
  const more = controls(root);
  more.button("A third of the peers leave", () => leave(1 / 3));
  more.button("All come back", () => {
    gone = new Set();
    steps.restart();
    run();
  });
  more.button("Other random picks", () => {
    seed += 1;
    steps.restart();
    run();
  });

  const view = new View(canvas, { flat: true });
  let seed = 4;
  let gone = new Set();
  /** One entry per round: its messages, and who knows the news after it. */
  let rounds = [];
  let contacts = [];
  let chosen = -1;
  let time = 0;
  let dirty = true;

  /** Peers that are still there leave, but never the one that starts. */
  function leave(share) {
    const here = Array.from({ length: count.value - 1 }, (_, i) => i + 1).filter((peer) => !gone.has(peer));
    const number = Math.round(share * here.length);
    // Every third one or so. The places on the disc have no meaning, so this looks like chance.
    for (let i = 0; i < number; i++) gone.add(here[Math.floor((i * here.length) / number)]);
    steps.restart();
    run();
  }

  function run() {
    const peers = new GossipPeers(count.value, CONTACTS, seed);
    for (const peer of gone) peers.setHere(peer, false);
    peers.tell(0);
    contacts = Array.from({ length: count.value }, (_, peer) => Array.from(peers.contacts(peer)));
    rounds = [{ messages: [], heard: Array.from(peers.heard()), informed: 1 }];
    const all = count.value - gone.size;
    while (rounds.at(-1).informed < all && rounds.length <= LONGEST) {
      const messages = groups(peers.round(fanout.value, loss.value / 100), 3).map(([from, to, outcome]) => ({ from, to, outcome }));
      rounds.push({ messages, heard: Array.from(peers.heard()), informed: peers.informed });
    }
    peers.free();
    steps.setMax(rounds.length - 1);
  }

  function show() {
    time = 0;
    dirty = true;
    const step = Math.min(steps.step, rounds.length - 1);
    const sent = rounds.slice(0, step + 1).flatMap((round) => round.messages);
    const all = count.value - gone.size;
    const complete = rounds.at(-1).informed === all;
    numbers.set({
      informed: `${rounds[step].informed} of ${all}`,
      messages: sent.length,
      wasted: sent.filter((m) => m.outcome !== NEW).length,
      rounds: complete ? rounds.length - 1 : "never",
    });
    say(explain(step, all, complete));
  }

  function explain(step, all, complete) {
    if (step === 0) return `Peer 0 has news. It knows ${Math.min(CONTACTS, count.value - 1)} other peers, and there is no server. Click a peer to see its contacts, and once more to let it leave.`;
    const { messages, informed } = rounds[step];
    const before = rounds[step - 1].informed;
    const fresh = informed - before;
    const lead = `Round ${step}: ${before === 1 ? "one peer tells" : `${before} peers tell`} ${fanout.value} ${fanout.value === 1 ? "contact" : "contacts"}${before === 1 ? "" : " each"}.`;
    if (informed === all) return `${lead} Now all ${all} know the news, after ${step} rounds. Nobody had a list of all peers, and nobody gave orders.`;
    if (step === rounds.length - 1 && !complete) return `${lead} ${all - informed} peers will never hear it, because all who know them have left or never send to them.`;
    const wasted = messages.filter((m) => m.outcome === GONE || m.outcome === LOST).length;
    const known = messages.filter((m) => m.outcome === KNOWN).length;
    if (known < 0.3 * messages.length) return `${lead} ${fresh} of the ${messages.length} messages find somebody new, so the number grows from ${before} to ${informed}.${wasted ? ` ${wasted} ${wasted === 1 ? "goes" : "go"} to nobody.` : ""}`;
    return `${lead} Many know it already, so only ${fresh} of the ${messages.length} messages are news. The last peers take some extra rounds.`;
  }

  /** The disc with the peers and the curve, next to each other or one above the other. */
  function layout() {
    const { width, height } = view;
    const wide = width >= 700;
    const side = wide ? Math.min(height, 0.52 * width) : width;
    const radius = side / 2 - 20;
    const center = [side / 2, side / 2];
    const chart = wide ? [side + 70, 46, width - side - 96, height - 96] : [44, side + 30, width - 64, height - side - 70];
    return { wide, radius, center, chart, dot: Math.min(wide ? 13 : 11, (0.8 * radius) / Math.sqrt(count.value)) };
  }

  function fit() {
    const width = canvas.clientWidth;
    canvas.style.height = width >= 700 ? "440px" : `${width + 220}px`;
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  /** Places on a disc with the same room for each, like the seeds of a sunflower. */
  function spot(peer, { center, radius }) {
    const r = radius * Math.sqrt((peer + 0.5) / count.value);
    const angle = peer * Math.PI * (3 - Math.sqrt(5));
    return [center[0] + r * Math.cos(angle), center[1] + r * Math.sin(angle)];
  }

  canvas.style.cursor = "pointer";
  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    const shape = layout();
    const far = (peer) => {
      const [u, v] = spot(peer, shape);
      return Math.hypot(x - u, y - v);
    };
    const best = Array.from({ length: count.value }, (_, i) => i).reduce((a, b) => (far(b) < far(a) ? b : a));
    if (far(best) > 2 * shape.dot) chosen = -1;
    else if (best === chosen && best > 0) {
      gone.has(best) ? gone.delete(best) : gone.add(best);
      run();
    } else chosen = best;
    dirty = true;
  });

  function drawPeers(c, shape) {
    const step = Math.min(steps.step, rounds.length - 1);
    const { messages, heard } = rounds[step];
    const t = Math.min(1, time / FLIGHT);
    if (chosen >= 0 && chosen < count.value) for (const other of contacts[chosen]) segment(c, ...spot(chosen, shape), ...spot(other, shape), fade(colors.s1, 0.55), 1.5, [3, 4]);
    for (const { from, to, outcome } of messages) {
      const [a, b] = [spot(from, shape), spot(to, shape)];
      const part = outcome === LOST ? Math.min(t, 0.5) : t;
      const head = [a[0] + part * (b[0] - a[0]), a[1] + part * (b[1] - a[1])];
      const color = outcome === NEW ? colors.s2 : outcome === KNOWN ? colors.muted : colors.bad;
      segment(c, ...a, ...head, fade(color, outcome === NEW ? 0.9 : 0.3), outcome === NEW ? 2 : 1.2);
      if (outcome === LOST && t >= 0.5) cross(c, ...head, 3.5, colors.bad, 1.8);
      else if (t < 1) disc(c, ...head, outcome === NEW ? 3.5 : 2.5, color);
    }
    for (let peer = 0; peer < count.value; peer++) {
      const [x, y] = spot(peer, shape);
      const left = gone.has(peer);
      const round = heard[peer];
      const fresh = round === step && step > 0;
      const knows = round >= 0 && (!fresh || t >= 1);
      if (left) {
        disc(c, x, y, shape.dot, colors.stage, fade(colors.muted, 0.6), 1.2);
        cross(c, x, y, 0.35 * shape.dot, fade(colors.bad, 0.8), 1.8);
      } else disc(c, x, y, shape.dot, knows ? (fresh ? colors.s2 : colors.s1) : colors.shape, peer === chosen ? colors.ink : colors.stage, peer === chosen ? 2.5 : 1.5);
      // The number is the round in which it heard the news.
      if (knows && !left && shape.dot >= 7.5) write(c, String(round), x, y + 0.5, { size: Math.min(12, 1.2 * shape.dot), color: "#ffffff" });
    }
  }

  function drawCurve(c, { chart: [left, top, w, height], wide }) {
    const step = Math.min(steps.step, rounds.length - 1);
    const all = count.value - gone.size;
    const most = Math.max(rounds.length - 1, 6);
    const x = (round) => left + (round / most) * w;
    const y = (n) => top + height - (n / all) * height;
    write(c, wide ? "Peers that know the news, after each round" : "Peers that know the news", left - 30, top - 24, { size: 13, align: "left", weight: 400, color: colors["ink-2"] });
    for (const share of [0, 0.5, 1]) {
      segment(c, left, y(share * all), left + w, y(share * all), colors.line, 1);
      write(c, String(Math.round(share * all)), left - 8, y(share * all), { size: 11, align: "right", weight: 400, color: colors.muted });
    }
    for (let round = 0; round <= most; round += most > 14 ? 5 : most > 9 ? 2 : 1) write(c, String(round), x(round), top + height + 14, { size: 11, weight: 400, color: colors.muted });
    write(c, "Round", left + w / 2, top + height + 32, { size: 12, weight: 400, color: colors["ink-2"] });
    // If every message found somebody new, the number would grow by this factor in each round.
    c.beginPath();
    const limit = Math.log(all) / Math.log(1 + fanout.value);
    for (let i = 0; i <= 40; i++) c.lineTo(x((i / 40) * limit), y((1 + fanout.value) ** ((i / 40) * limit)));
    c.setLineDash([5, 5]);
    c.strokeStyle = colors.muted;
    c.lineWidth = 1.5;
    c.stroke();
    c.setLineDash([]);
    write(c, `times ${1 + fanout.value}`, x(limit) + 6, y(0.93 * all), { size: 11.5, align: "left", weight: 400, color: colors["ink-2"], halo: true });
    c.beginPath();
    rounds.slice(0, step + 1).forEach((round, i) => c.lineTo(x(i), y(round.informed)));
    c.strokeStyle = colors.s1;
    c.lineWidth = 2.5;
    c.stroke();
    rounds.slice(0, step + 1).forEach((round, i) => disc(c, x(i), y(round.informed), 4.5, i === step && i ? colors.s2 : colors.s1, colors.stage, 1.5));
  }

  function draw() {
    const shape = layout();
    view.clear();
    drawPeers(view.context, shape);
    drawCurve(view.context, shape);
  }

  run();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (time < FLIGHT) {
        time = Math.min(FLIGHT, time + dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
