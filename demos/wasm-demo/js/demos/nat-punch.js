// Two computers behind home routers look for a direct way: STUN, hole punching, and a relay if it fails.

import { View, colors } from "../view.js";
import { caption, h, player, readouts, stage } from "../ui.js";
import { KINDS, addressOf, along, drawHome, drawLetter, drawPlace, drawRefusal, drawWay, ends, partAt, portOf, routerTable } from "../nat-scene.js";

const HOME = { A: "192.168.1.10:5000", B: "192.168.1.20:5000" };
const REASONS = { address: "Unknown address", port: "Wrong port", line: "No such port" };
const PHASES = { "who am I": "1. Ask the server", "you are": "1. Ask the server", "other is": "2. Learn about the other", hello: "3. Say hello", lend: "4. Use a relay", lent: "4. Use a relay", tell: "4. Use a relay", data: "4. Use a relay" };
/** Seconds that a letter travels. */
const TRAVEL = 1.9;

export function mount(root, { NatConnection, natPairs }) {
  const pairs = pairTable(root, natPairs(), (a, b) => {
    kinds = [a, b];
    steps.restart();
    run();
  });
  const canvas = stage(root, "Computer A and computer B, each behind its router, and a server and a relay on the internet. Letters travel between them");
  const steps = player(root, { label: "Letter", interval: TRAVEL + 1.5, onChange: () => show() });
  const say = caption(root);
  const [tables, notes] = [[], []];
  const pair = h("div", { class: "pair" });
  for (const name of ["A", "B"]) {
    const side = h("div");
    const note = h("p", { class: "note" });
    side.append(h("h3", {}, `Table of router ${name}`));
    tables.push(routerTable(side));
    side.append(note);
    notes.push(note);
    pair.append(side);
  }
  root.append(pair);
  const numbers = readouts(root, { phase: "Phase", refused: "Thrown away", way: "Way at the end" });

  const view = new View(canvas, { flat: true });
  let kinds = ["port", "port"];
  let letters = [];
  let direct = true;
  let time = 0;
  let dirty = true;

  function run() {
    const connection = new NatConnection(...kinds);
    direct = connection.direct;
    letters = Array.from({ length: connection.count }, (_, i) => {
      const [from, to, source, target, note, address, refused, a, b] = connection.step(i);
      return { from, to, source, target, note, address, refused, knows: [a, b], tables: [connection.table(i, false), connection.table(i, true)] };
    });
    connection.free();
    pairs(kinds);
    steps.setMax(letters.length);
  }

  /** What a letter looks like before and after a router has changed it. */
  function sides(letter) {
    const outside = { from: letter.source, to: letter.target };
    const start = HOME[letter.from] ? { ...outside, from: HOME[letter.from] } : outside;
    const end = HOME[letter.to] ? { ...outside, to: HOME[letter.to] } : outside;
    return { start, outside, end };
  }

  function show() {
    time = 0;
    dirty = true;
    const index = steps.step - 1;
    const letter = letters[index];
    ["A", "B"].forEach((name, i) => {
      const used = letter?.from === name ? portOf(letter.source) : letter?.to === name && !letter.refused ? portOf(letter.target) : "";
      tables[i](letter?.tables[i] ?? [], used, kinds[i]);
      const known = letter?.knows[i];
      const other = name === "A" ? "B" : "A";
      notes[i].textContent = !known ? `${name} does not know where ${other} is.` : letter.note === "data" && name === "A" ? "A sends to B over the relay." : `${name} sends to ${other} at ${known}.`;
    });
    numbers.set({
      phase: letter ? PHASES[letter.note] : "Start",
      refused: letters.slice(0, steps.step).filter((l) => l.refused).length,
      way: direct ? "Direct" : "Over the relay",
    });
    say(explain(letter, index));
  }

  function explain(letter, index) {
    if (!letter) return "A and B want to talk, but neither knows the public address of the other. Both know one server.";
    const { from, to } = letter;
    const last = index === letters.length - 1;
    const symmetric = (name) => kinds[name === "A" ? 0 : 1] === "symmetric";
    if (letter.note === "who am I") return `${from} asks the server: “Which address do you see?” The router of ${from} writes a line into its table, and puts its own address on the letter.`;
    if (letter.note === "you are") return `The server answers: “I see you at ${letter.address}.” The router of ${to} finds the line and lets the answer in.`;
    if (letter.note === "other is" && addressOf(letter.address) !== "198.51.100.7") return `The server tells ${to} that the other one is at ${letter.address}.`;
    if (letter.note === "hello") {
      const changed = symmetric(from) ? ` Router ${from} is symmetric. It uses port ${portOf(letter.source)} for this new destination, and not the port that the server saw.` : "";
      const own = letter.tables[to === "A" ? 0 : 1];
      const wrote = own.some((text, i) => i % 3 === 2 && text.includes(addressOf(letter.source)));
      if (letter.refused === "address" && wrote) return `${from} says hello to port ${portOf(letter.target)}, which the server saw. But router ${to} only uses this port for the server. Its line for ${from} has another port, so it throws the letter away.${changed}`;
      if (letter.refused === "address") return `${from} says hello. Router ${to} throws it away, because ${to} never wrote to this address. But router ${from} now has a line for ${to}: that is the hole.${changed}`;
      if (letter.refused === "port") return `${from} says hello again. ${to} has written to port ${portOf(letter.knows[to === "A" ? 0 : 1])} of ${from}, but this letter comes from port ${portOf(letter.source)}. Router ${to} looks at the port and throws it away.`;
      if (last) return `This time, the letter gets through as well. Now both can hear each other, and the server is not needed any more.${changed}`;
      return `${from} says hello, and router ${to} lets it in, ${kinds[to === "A" ? 0 : 1] === "full" ? "because it lets everybody use this port" : `because ${to} has written to ${from} before`}. ${to} will answer to where it came from.${changed}`;
    }
    if (letter.note === "lend") return "Both have tried twice, and it did not work. So A asks a relay on the open internet for help.";
    if (letter.note === "lent") return `The relay lends A the address ${letter.address}. Whatever arrives there, it passes on to A.`;
    if (letter.note === "tell") return "A tells the server where it can be reached now.";
    if (letter.note === "other is") return `The server passes it on: “You can reach A at ${letter.address}.”`;
    if (from === "B") return "B sends to the relay. Its router allows that, because B only writes to the outside.";
    if (from === "A") return "A answers over the same relay.";
    if (last) return "The relay passes it on to B. It works with every router, but all data takes the longer way, and somebody has to pay for the relay.";
    return `The relay passes it on to ${to}. The router lets it in, because ${to} has written to the relay before.`;
  }

  function layout() {
    const { width, height } = view;
    const wide = width >= 640;
    const [x0, x1] = wide ? [0.09 * width, 0.29 * width] : [0.2 * width, 0.2 * width];
    const [y0, y1] = wide ? [0.66 * height, 0.66 * height] : [0.8 * height, 0.49 * height];
    const home = wide ? [12, 0.4 * height, 0.29 * width + 34, 0.6 * height - 12] : [6, 0.38 * height, 0.4 * width - 12, 0.62 * height - 6];
    const top = (wide ? 0.13 : 0.08) * height;
    return {
      wide, home, other: [width - home[0] - home[2], ...home.slice(1)],
      A: [x0, y0], RA: [x1, y1], RB: [width - x1, y1], B: [width - x0, y0],
      Server: [(wide ? 0.4 : 0.3) * width, top], Relay: [(wide ? 0.6 : 0.7) * width, top],
    };
  }

  function fit() {
    canvas.style.height = canvas.clientWidth >= 640 ? "350px" : "430px";
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  /** All points of the way of a letter, and which of them are routers. */
  function wayOf(letter, shape) {
    const points = [];
    for (const [name, atStart] of [[letter.from, true], [letter.to, false]]) {
      const stops = HOME[name] ? [shape[name], shape[`R${name}`]] : [shape[name]];
      points.push(...(atStart ? stops : stops.reverse()));
    }
    return points;
  }

  function draw() {
    const c = view.context;
    const shape = layout();
    const small = !shape.wide;
    const letter = letters[steps.step - 1];
    view.clear();
    drawHome(c, shape.home, "Home of A", small);
    drawHome(c, shape.other, "Home of B", small);
    drawWay(c, [shape.A, shape.RA, shape.RB, shape.B]);
    for (const router of ["RA", "RB"]) for (const name of ["Server", "Relay"]) drawWay(c, [shape[router], shape[name]]);
    const way = letter && wayOf(letter, shape);
    const last = way?.length - (letter?.refused ? 2 : 1);
    if (way) drawWay(c, way.slice(0, last + 1), colors.s1, 3);
    const place = (key, icon, name, address, color) => drawPlace(c, { x: shape[key][0], y: shape[key][1], icon, name, address, color, small });
    const local = (name) => (small ? addressOf(HOME[name]) : HOME[name]);
    place("A", "laptop", "A", local("A"), colors.s1);
    place("B", "laptop", "B", local("B"), colors.s1);
    place("RA", "router", "Router A", "203.0.113.5", colors.s2);
    place("RB", "router", "Router B", "203.0.113.80", colors.s2);
    place("Server", "server", "Server", "198.51.100.1", colors.s3);
    place("Relay", "server", "Relay", "198.51.100.7", letter?.note === "data" || letter?.note === "lend" || letter?.note === "lent" ? colors.s3 : colors.muted);
    if (!letter) return;
    const stop = partAt(way, last);
    const [first, final] = ends(way, small);
    const part = first + (final - first) * Math.min(1, time / TRAVEL);
    if (letter.refused && part >= stop) {
      const [x, y] = way[last];
      drawRefusal(c, x, y - (small ? 34 : 30), REASONS[letter.refused]);
      return;
    }
    const [x, y, piece] = along(way, part);
    const { start, outside, end } = sides(letter);
    // The first piece is at home if the sender is, and so is the last one for the receiver.
    const before = HOME[letter.from] && piece === 0;
    const after = HOME[letter.to] && piece === way.length - 2;
    const text = before ? start : after ? end : outside;
    drawLetter(c, view, x, y, { ...text, fresh: before ? "" : after ? "to" : HOME[letter.from] ? "from" : "", small });
  }

  run();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (steps.step && time < TRAVEL) {
        time = Math.min(TRAVEL, time + dt);
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}

/** All pairs of routers as buttons. Returns a function that marks the chosen pair. */
function pairTable(root, direct, onPick) {
  const buttons = [];
  const name = (i) => KINDS[i][1];
  const row = (a) => h("tr", {}, h("th", { scope: "row" }, name(a)), ...KINDS.map((_, b) => {
    const works = direct[4 * a + b] === 1;
    const button = h("button", { type: "button", "data-way": works ? "direct" : "relay", "aria-label": `Router A ${name(a)}, router B ${name(b)}: ${works ? "direct" : "relay"}`, onclick: () => onPick(KINDS[a][0], KINDS[b][0]) }, works ? "Direct" : "Relay");
    buttons.push(button);
    return h("td", {}, button);
  }));
  root.append(h("div", { class: "wide-scroll" }, h("table", { class: "router-pairs" },
    h("thead", {},
      h("tr", {}, h("td"), h("th", { colspan: 4 }, "Router of B")),
      h("tr", {}, h("th", { scope: "col" }, "Router of A"), ...KINDS.map(([, text]) => h("th", { scope: "col" }, text)))),
    h("tbody", {}, ...KINDS.map((_, a) => row(a))))));
  return ([a, b]) => {
    const chosen = 4 * KINDS.findIndex(([id]) => id === a) + KINDS.findIndex(([id]) => id === b);
    buttons.forEach((button, i) => button.setAttribute("aria-pressed", i === chosen));
  };
}
