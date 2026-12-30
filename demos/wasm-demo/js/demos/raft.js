// Five computers that agree on a list with Raft, while the visitor stops them and cuts the network.

import { View, colors, fade } from "../view.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { box, cross, disc, groups, place, segment, write } from "../networks.js";
import { report } from "../uml.js";

const COUNT = 5;
const MAJORITY = 3;
/** The longest time that a computer waits for its leader, in milliseconds. */
const PATIENCE = 300;
const HEARTBEAT = 50;
/** Time between two values that are sent by themselves. */
const PAUSE = 130;
const [FOLLOWER, CANDIDATE, LEADER] = [0, 1, 2];
const TERMS = ["s1", "s2", "s3", "low"];
const ROLES = ["follower", "candidate", "leader"];

export function mount(root, { RaftCluster }) {
  const canvas = stage(root, "Five computers in a ring with messages between them, and the log of each computer");
  legend(root, [["s1", "Leader"], ["s2", "Candidate, and votes"], ["muted", "Follower, heartbeats and answers"], ["s3", "New entry"], ["bad", "Lost, or a no"]]);
  const say = caption(root);
  const bar = controls(root);
  const pause = bar.button("Pause", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Go on";
  });
  bar.button("Send a value", () => send());
  bar.button("Stop the leader", () => {
    const leader = leaders()[0];
    if (leader !== undefined) toggle(leader);
  });
  const cut = bar.button("Cut the network", () => split(sides.some(Boolean) ? null : leaders()[0] ?? 0));
  bar.button("Start again", () => begin());
  const more = controls(root);
  const speed = more.slider("Milliseconds in one second", { min: 20, max: 400, step: 10, value: 70 });
  const loss = more.slider("Lost messages", { min: 0, max: 60, step: 5, value: 0, format: (v) => `${v}%` }, () => cluster.setNetwork(DELAY, loss.value / 100));
  const auto = more.toggle("Send values all the time", true);
  const switches = h("div", { class: "example-selector", role: "group", "aria-label": "Computers that run. Press one to stop or start it" });
  const buttons = Array.from({ length: COUNT }, (_, id) => h("button", { type: "button", onclick: () => toggle(id) }, `Computer ${id + 1}`));
  switches.append(...buttons);
  root.append(switches);
  const numbers = readouts(root, { leader: "Leader", term: "Term", committed: "Committed entries", open: "Open entries", time: "Time" });

  const view = new View(canvas, { flat: true });
  const DELAY = 14;
  let cluster = null;
  let running = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  pause.textContent = running ? "Pause" : "Go on";
  let nodes = [];
  let logs = [];
  let messages = [];
  let sides = [];
  let value = 0;
  let nextValue = 0;
  let rest = 0;
  let dirty = true;

  function begin() {
    cluster?.free();
    cluster = new RaftCluster(COUNT, 4);
    cluster.setNetwork(DELAY, loss.value / 100);
    value = 0;
    nextValue = 0;
    split(null);
  }

  /** Reads the whole state. */
  function read() {
    nodes = groups(cluster.nodes(), 6).map(([on, term, role, committed, timer, vote]) => ({ on: on === 1, term, role, committed, timer, vote }));
    logs = nodes.map((_, id) => groups(cluster.log(id), 2).map(([term, v]) => ({ term, value: v })));
    messages = groups(cluster.messages(), 6).map(([from, to, kind, yes, part, lost]) => ({ from, to, kind, yes, part, lost: lost === 1 || sides[from] !== sides[to] }));
    show();
  }

  /** Running leaders, the newest first. An old one may not know yet that there is a new one. */
  const leaders = () =>
    nodes.map((node, id) => ({ ...node, id })).filter((n) => n.on && n.role === LEADER).sort((a, b) => b.term - a.term).map((n) => n.id);

  /** Each side of a cut has its own users, and they talk to the leader that they reach. */
  function send() {
    for (const id of leaders()) cluster.propose(id, (value = (value % 99) + 1));
    read();
  }

  function toggle(id) {
    cluster.setRunning(id, !nodes[id].on);
    read();
  }

  /** Cuts off one computer and its neighbor, or connects all. */
  function split(first) {
    sides = Array.from({ length: COUNT }, (_, id) => (first !== null && (id === first || id === (first + 1) % COUNT) ? 1 : 0));
    cluster.split(Uint32Array.from(sides));
    cut.textContent = first === null ? "Cut the network" : "Repair the network";
    read();
  }

  function show() {
    dirty = true;
    const [first, second] = leaders();
    const committed = Math.max(...nodes.map((n) => n.committed));
    const longest = Math.max(...nodes.map((n, id) => (n.on ? logs[id].length - n.committed : 0)));
    numbers.set({
      leader: first === undefined ? "none" : `Computer ${first + 1}`,
      term: Math.max(...nodes.map((n) => n.term)),
      committed,
      open: longest,
      time: `${cluster.now} ms`,
    });
    nodes.forEach((node, id) => {
      buttons[id].classList.toggle("active", node.on);
      buttons[id].setAttribute("aria-pressed", node.on);
    });
    say(explain(first, second));
    report("raft", ...ROLES.filter((_, role) => nodes.some((n) => n.on && n.role === role)));
  }

  const names = (ids) => ids.map((id) => id + 1).join(" and ");

  function explain(first, second) {
    const on = nodes.filter((n) => n.on).length;
    const candidate = nodes.findIndex((n) => n.on && n.role === CANDIDATE);
    if (on < MAJORITY) return `Only ${on} of 5 computers run. That is no majority, so nothing can be committed any more. It is better to stop than to be wrong.`;
    const isCut = sides.some(Boolean);
    const small = first === undefined ? undefined : [first, second].find((id) => id !== undefined && sides[id] === 1);
    if (isCut && small !== undefined) {
      const start = `Computer ${small + 1} still leads its side, but it only reaches 2 of 5 computers. Its new entries stay open and never get committed.`;
      const other = [first, second].find((id) => id !== undefined && sides[id] === 0);
      return other === undefined ? `${start} On the other side, the clocks run down.` : `${start} The other side has chosen computer ${other + 1} and goes on.`;
    }
    if (candidate >= 0) return `The clock of computer ${candidate + 1} ran out. It starts term ${nodes[candidate].term} and asks all for their vote. It needs 3 of 5.`;
    if (first === undefined) return "There is no leader. The clocks run down, and the first computer whose clock ends will ask for votes.";
    if (isCut) return `The network is cut, but computer ${first + 1} still reaches a majority. The cut-off computers ${names([0, 1, 2, 3, 4].filter((id) => sides[id]))} miss the new entries.`;
    return `Computer ${first + 1} leads. It sends each value to all others, and commits it when 3 of 5 have it. Its heartbeats start the clocks of the others again.`;
  }

  /** The ring on the left and the logs on the right, or one above the other on a phone. */
  function layout() {
    const width = canvas.clientWidth;
    const wide = width >= 640;
    const side = wide ? Math.min(390, 0.46 * width) : width;
    const height = wide ? 390 : 330;
    return {
      wide, side, center: [side / 2, height / 2 + 8], radius: Math.min(side, height) / 2 - 56, r: wide ? 27 : 24,
      logs: wide ? { x: side + 16, y: 44, row: 66 } : { x: 14, y: height + 26, row: 50 },
      height: wide ? height : height + 26 + 5 * 50,
    };
  }

  function fit() {
    canvas.style.height = `${layout().height}px`;
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  const at = (id, { center, radius }, far = 1) => {
    const angle = (2 * Math.PI * id) / COUNT - Math.PI / 2;
    return [center[0] + far * radius * Math.cos(angle), center[1] + far * radius * Math.sin(angle)];
  };

  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    const shape = layout();
    const id = nodes.findIndex((_, i) => {
      const [u, v] = at(i, shape);
      return Math.hypot(x - u, y - v) < shape.r + 10;
    });
    if (id >= 0) toggle(id);
  });
  canvas.style.cursor = "pointer";

  function draw() {
    const c = view.context;
    const shape = layout();
    const { r } = shape;
    view.clear();
    // The cut goes between the two computers of the smaller side and the others.
    const cutOff = sides.findIndex((side, id) => side && !sides[(id + COUNT - 1) % COUNT]);
    if (cutOff >= 0) {
      const [x0, y0] = at(cutOff - 0.5, shape, 1.35);
      const [x1, y1] = at(cutOff + 1.5, shape, 1.35);
      segment(c, x0, y0, x1, y1, colors.bad, 3, [8, 7]);
    }
    for (const message of messages) {
      const [[x0, y0], [x1, y1]] = [at(message.from, shape), at(message.to, shape)];
      const length = Math.hypot(x1 - x0, y1 - y0);
      const part = Math.min(message.part, message.lost ? 0.5 : 1);
      // From edge to edge of the discs, and a bit to the side, so that a message and its answer do not meet.
      const along = (r + part * (length - 2 * r)) / length;
      const [sx, sy] = [(-5 * (y1 - y0)) / length, (5 * (x1 - x0)) / length];
      const [x, y] = [x0 + along * (x1 - x0) + sx, y0 + along * (y1 - y0) + sy];
      if (message.lost && message.part >= 0.5) cross(c, x, y, 5, colors.bad);
      else if (message.kind === 3) box(c, x - 6, y - 6, 12, 12, { fill: colors.s3, radius: 3 });
      else if (message.kind === 2) disc(c, x, y, 4, colors.muted);
      else if (message.kind === 4) disc(c, x, y, 3.5, colors.stage, message.yes ? colors.muted : colors.bad);
      else disc(c, x, y, 6, message.kind === 0 ? colors.s2 : colors.stage, message.kind === 0 ? colors.stage : message.yes ? colors.s2 : colors.bad, 2.5);
    }
    nodes.forEach((node, id) => {
      const [x, y] = at(id, shape);
      const color = !node.on ? colors.shape : [colors.muted, colors.s2, colors.s1][node.role];
      disc(c, x, y, r, node.on ? color : fade(color, 0.35), colors.stage, 2);
      const ink = !node.on ? colors.muted : node.role === FOLLOWER ? colors.stage : "#ffffff";
      write(c, String(id + 1), x, y - 4, { size: 17, color: ink });
      write(c, `term ${node.term}`, x, y + 11, { size: 10, color: ink });
      if (!node.on) {
        write(c, "stopped", x, y + r + 13, { size: 12, color: colors.muted });
        return;
      }
      // The clock: a leader waits for its next heartbeat, and all others for the leader.
      const left = Math.min(1, node.timer / (node.role === LEADER ? HEARTBEAT : PATIENCE));
      c.beginPath();
      c.arc(x, y, r + 6, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * left);
      c.strokeStyle = color;
      c.lineWidth = 4;
      c.stroke();
    });
    drawLogs(c, shape);
  }

  function drawLogs(c, { logs: { x, y, row } }) {
    const w = 27;
    const start = x + 26;
    const room = Math.floor((view.width - start - 6) / w);
    const longest = Math.max(...logs.map((log) => log.length));
    const from = Math.max(0, longest - room);
    write(c, longest ? from ? `Logs from entry ${from + 1} on. Filled: committed. Color: term.` : "Logs. Filled: committed. Color: term." : "Logs: still empty", x, y - 26, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    logs.forEach((log, id) => {
      const top = y + id * row;
      const node = nodes[id];
      write(c, String(id + 1), x + 8, top + 13, { size: 14, color: node.on ? colors.ink : colors.muted });
      segment(c, start, top + 30, view.width - 8, top + 30, colors.line, 1);
      c.globalAlpha = node.on ? 1 : 0.45;
      log.slice(from).forEach((entry, i) => {
        const color = colors[TERMS[entry.term % TERMS.length]];
        const sure = from + i < node.committed;
        const left = start + i * w;
        box(c, left + 1, top, w - 3, 25, { fill: sure ? color : fade(color, 0.12), stroke: color, width: 1.5, radius: 4 });
        write(c, String(entry.value), left + w / 2 - 0.5, top + 13, { size: 12, color: sure ? "#ffffff" : colors.ink });
      });
      c.globalAlpha = 1;
    });
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) {
        rest += dt * speed.value;
        const ticks = Math.min(Math.floor(rest), 60);
        rest -= Math.floor(rest);
        if (ticks > 0) {
          cluster.run(ticks);
          if (auto.checked && cluster.now >= nextValue) {
            nextValue = cluster.now + PAUSE;
            for (const id of leaders()) cluster.propose(id, (value = (value % 99) + 1));
          }
          read();
        }
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
