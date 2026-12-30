// One home router: what it writes into its table, and who gets in from outside.

import { View, colors } from "../view.js";
import { caption, choice, h, player, readouts, stage } from "../ui.js";
import { write } from "../networks.js";
import { KINDS, addressOf, along, drawHome, drawLetter, drawPlace, drawRefusal, drawWay, ends, partAt, portOf, routerTable } from "../nat-scene.js";

const LAPTOP = "192.168.1.10:5000";
const PHONE = "192.168.1.11:5000";
const WEB = "198.51.100.1:80";
const WEB_OTHER = "198.51.100.1:81";
const GAME = "198.51.100.2:80";
const STRANGER = "198.51.100.3:80";
const PLACES = { [LAPTOP]: "laptop", [PHONE]: "phone", [WEB]: "web", [WEB_OTHER]: "web", [GAME]: "game", [STRANGER]: "stranger" };

/** What happens, one after the other. What comes in goes to the first port of the laptop. */
const STORY = [
  { from: LAPTOP, to: WEB },
  { from: WEB, answer: true },
  { from: PHONE, to: WEB },
  { from: LAPTOP, to: GAME },
  { from: WEB_OTHER },
  { from: STRANGER },
];
/** Seconds that a letter travels. */
const TRAVEL = 2.2;

export function mount(root, { NatRouter }) {
  const kind = choice(root, "Kind of router", KINDS, "port", () => run());
  const canvas = stage(root, "A laptop and a phone at home, a router in the middle, and three computers on the internet. Letters travel between them");
  const steps = player(root, { label: "Letter", interval: TRAVEL + 1.6, onChange: () => show() });
  const say = caption(root);
  root.append(h("h3", {}, "The table of the router"));
  const table = routerTable(root);
  const numbers = readouts(root, { lines: "Lines in the table", inside: "Came in", refused: "Thrown away" });

  const view = new View(canvas, { flat: true });
  let letters = [];
  let time = 0;
  let dirty = true;

  /** Sends all letters once, and keeps the table after each one. */
  function run() {
    const router = new NatRouter(kind.value, 1);
    let first = "";
    letters = STORY.map(({ from, to, answer }) => {
      if (to) {
        const before = router.table().length;
        const seen = router.outgoing(from, to);
        first ||= seen;
        return { out: true, from, to, seen, isNew: router.table().length > before, port: portOf(seen), table: router.table() };
      }
      const reached = router.incoming(from, Number(portOf(first)));
      const refused = reached.includes(":") ? "" : reached;
      return { out: false, answer, from, to: first, seen: reached, refused, port: portOf(first), table: router.table() };
    });
    router.free();
    steps.setMax(STORY.length);
  }

  function show() {
    time = 0;
    dirty = true;
    const letter = letters[steps.step - 1];
    const done = letters.slice(0, steps.step).filter((l) => !l.out);
    table(letter?.table ?? [], letter?.refused === "" || letter?.out ? letter.port : "", kind.value);
    numbers.set({ lines: (letter?.table.length ?? 0) / 3, inside: done.filter((l) => !l.refused).length, refused: done.filter((l) => l.refused).length });
    say(explain(letter));
  }

  function explain(letter) {
    const name = KINDS.find(([id]) => id === kind.value)[1].toLowerCase();
    if (!letter) return "All computers at home share the one public address of the router. Its table is still empty. Press Next to send the first letter.";
    if (steps.step === 1) return `The laptop writes to the web server. The router adds a line, and changes the sender to its own address with port ${letter.port}. The server never sees the address of the laptop.`;
    if (letter.answer) return `The server answers to port ${letter.port}. The router finds the line with this port, and puts the address of the laptop back.`;
    if (letter.from === PHONE) return "The phone uses the same port 5000 as the laptop. So the router needs another public port for it, or it could not tell the answers apart.";
    if (letter.out && letter.isNew) return `The laptop writes to a game server. A symmetric router takes a new line with a new port, ${letter.port}, for each destination. The others would use the old line.`;
    if (letter.out) return `The laptop writes to a game server from the same port. A ${name} router uses its old line, so the laptop keeps the public port ${letter.port} for everybody.`;
    if (letter.from === WEB_OTHER) return letter.refused ? `The web server sends something from its port 81. The laptop only wrote to port 80, and a ${name} router looks at the port too. So it throws the letter away.` : `The web server sends something from its port 81. The laptop only wrote to port 80, but a ${name} router does not look at the port.`;
    return letter.refused ? "A stranger tries the port. The laptop never wrote to this address, so the letter ends here. Neither the laptop nor the stranger hears about it." : "Even a stranger gets in. A full cone router lets everybody use a port as soon as there is a line for it.";
  }

  function layout() {
    const { width, height } = view;
    const wide = width >= 640;
    if (wide) {
      const x = [0.12 * width, 0.42 * width, 0.86 * width];
      return {
        wide, home: [14, 14, 0.42 * width, height - 28],
        laptop: [x[0], 0.27 * height], phone: [x[0], 0.7 * height], router: [x[1], 0.47 * height],
        web: [x[2], 0.15 * height], game: [x[2], 0.47 * height], stranger: [x[2], 0.79 * height],
      };
    }
    return {
      wide, home: [8, 0.46 * height, width - 16, 0.54 * height - 8],
      laptop: [0.26 * width, 0.82 * height], phone: [0.74 * width, 0.82 * height], router: [0.5 * width, 0.5 * height],
      web: [0.17 * width, 0.08 * height], game: [0.5 * width, 0.08 * height], stranger: [0.83 * width, 0.08 * height],
    };
  }

  function fit() {
    canvas.style.height = canvas.clientWidth >= 640 ? "360px" : "430px";
  }
  new ResizeObserver(fit).observe(canvas);
  fit();

  function draw() {
    const c = view.context;
    const shape = layout();
    const small = !shape.wide;
    view.clear();
    drawHome(c, shape.home, small ? "Home" : "Home: private addresses");
    if (!small) write(c, "Internet: public addresses", shape.router[0] + 34, 28, { size: 11.5, align: "left", weight: 400, color: colors["ink-2"] });
    for (const name of ["laptop", "phone", "web", "game", "stranger"]) drawWay(c, [shape[name], shape.router]);
    const letter = letters[steps.step - 1];
    const way = letter && [shape[PLACES[letter.from]], shape.router, shape[letter.out ? PLACES[letter.to] : "laptop"]];
    if (way) drawWay(c, letter.refused ? way.slice(0, 2) : way, colors.s1, 3);
    const place = (name, icon, text, address, color) => drawPlace(c, { x: shape[name][0], y: shape[name][1], icon, name: text, address, color, small });
    place("laptop", "laptop", "Laptop", LAPTOP, colors.s1);
    place("phone", "phone", "Phone", PHONE, colors.s1);
    place("web", "server", "Web server", addressOf(WEB));
    place("game", "server", "Game server", addressOf(GAME));
    place("stranger", "laptop", "Stranger", addressOf(STRANGER));
    place("router", "router", "Router", "203.0.113.5", colors.s2);
    if (!letter) return;
    const half = partAt(way, 1);
    const [start, end] = ends(way, small);
    const part = start + (end - start) * Math.min(1, time / TRAVEL);
    const passed = part > half;
    const [x, y] = along(way, letter.refused ? Math.min(part, half) : part);
    const inside = letter.out ? !passed : passed;
    const from = letter.out && !inside ? letter.seen : letter.from;
    const to = !letter.out && inside ? letter.seen : letter.to;
    if (letter.refused && passed) drawRefusal(c, x, y - 4, letter.refused === "port" ? "Wrong port" : "Unknown address");
    else drawLetter(c, view, x, y, { from, to, fresh: passed ? (letter.out ? "from" : "to") : "", small });
  }

  run();
  show();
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
