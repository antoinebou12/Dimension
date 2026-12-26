// A frame as bytes. Goes through its fields, and shows which checks notice a changed bit.

import { View, colors, fade, mix } from "../view.js";
import { caption, choice, controls, h, legend, player, readouts, stage } from "../ui.js";
import { box, field, hexByte, place, problem, write } from "../networks.js";

const KINDS = [["udp", "UDP"], ["tcp", "TCP"], ["dns", "DNS question"], ["ping", "Ping"]];
const CONTENT = { udp: "Hello, network!", tcp: "Hello, network!", dns: "example.com", ping: "Are you there?" };
const PORTS = { udp: [49152, 7], tcp: [49152, 80], dns: [49152, 53], ping: [0, 0] };
const LAYERS = ["muted", "s1", "s2", "s3"];
const INNER = { udp: "UDP", dns: "UDP", tcp: "TCP", ping: "ICMP" };

const PROTOCOLS = { 1: "ICMP", 6: "TCP", 17: "UDP" };
const FLAGS = ["FIN", "SYN", "RST", "PSH", "ACK", "URG", "ECE", "CWR"];
const mac = (bytes) => bytes.map(hexByte).join(":");
const address = (bytes) => bytes.join(".");

function flagList(value) {
  const names = FLAGS.filter((_, i) => (value >> i) & 1);
  return names.length ? `${names.join(" and ")} ${names.length > 1 ? "are" : "is"} set.` : "Nothing is set.";
}

/** What the bits of a field say. Gets the number and the bytes. */
const MEANING = {
  "Destination card": (_, b) => `The hardware address of the next network card: ${mac(b)}.`,
  "Source card": (_, b) => `The hardware address of the card that sends: ${mac(b)}. Every router on the way puts new ones here.`,
  Type: (v, _, layer) => (layer === 0 ? (v === 0x0800 ? "0800 means that an IPv4 packet comes next." : "An unknown type. The receiver would not know what comes next.") : `${v}: ${v === 8 ? "a ping asks for an answer." : v === 0 ? "the answer to a ping." : "another kind of message."}`),
  Version: (v) => `Version ${v} of the Internet Protocol.`,
  "Header length": (v) => `${v} times 4 bytes, so the header has ${4 * v} bytes.`,
  Service: (v) => `${v}: ${v ? "a wish for a special treatment." : "no special wishes."}`,
  "Total length": (v) => `${v} bytes from here to the end of the data. The padding of Ethernet does not count.`,
  Identification: (v) => `${v}. If a router has to cut the packet, all pieces keep this number.`,
  Flags: (v, _, layer) => (layer === 1 ? `${v & 2 ? "Do not cut this packet into pieces." : "Routers may cut this packet."}` : flagList(v)),
  "Fragment offset": (v) => `${v}: ${v ? "this is a piece from the middle." : "this is not a piece of a larger packet."}`,
  "Time to live": (v) => `${v}. Every router takes one away and drops the packet at zero, so it cannot run in circles forever.`,
  Protocol: (v) => `${v} means ${PROTOCOLS[v] ?? "something unknown"}. This says how to read the next header.`,
  "Header checksum": () => "A sum over the 20 bytes of this header, and of nothing else.",
  "Source address": (_, b) => `The sender, ${address(b)}.`,
  "Destination address": (_, b) => `The receiver, ${address(b)}. Routers look at this field to find the way.`,
  "Source port": (v) => `Port ${v}: the program that sends. The answer goes back to it.`,
  "Destination port": (v) => `Port ${v}: the program that should get the data${{ 53: ", here a DNS server", 80: ", here a web server", 7: ", here one that sends everything back" }[v] ?? ""}.`,
  Length: (v) => `${v} bytes for this header and the data.`,
  Checksum: () => "A sum over this header and the data. For UDP and TCP, it also covers both addresses.",
  "Sequence number": (v, _, layer, kind) => (kind === "ping" ? `Question number ${v}.` : `The first byte of the data is byte ${v} of the stream.`),
  "Acknowledgment number": (v) => `The sender has everything before byte ${v} of the other direction.`,
  Reserved: () => "Not used.",
  Window: (v) => `The sender has room for ${v} more bytes.`,
  "Urgent pointer": () => "A mark for urgent data, which nobody uses today.",
  Code: (v) => `${v}: more details about the type.`,
  Identifier: (v) => `${v}: which program asked.`,
  "Question number": (v) => `${v}. The answer will have the same number.`,
  Questions: (v) => `${v} question follows.`,
  Answers: (v) => `${v}, because the server has not answered yet.`,
  Authorities: (v) => `${v}. Only answers use this.`,
  Additional: (v) => `${v}. Only answers and extensions use this.`,
  Name: () => "The name to look up. Each part has its length in front, and a zero ends it.",
  "Record type": (v) => `${v}: ${v === 1 ? "the question is for an IPv4 address." : "another kind of record."}`,
  Class: (v) => `${v}: ${v === 1 ? "the Internet." : "another network."}`,
  Data: (_, b) => `“${String.fromCharCode(...b.map((x) => (x >= 32 && x < 127 ? x : 183)))}”, which only the program at the end reads.`,
  Padding: () => "Zeros, because a frame on a cable must have at least 64 bytes with its check.",
  "Frame check": () => "A CRC-32 over the whole frame. The network card tests it before any program sees the frame.",
};

/** Height of a row in pixels. */
const ROW = 38;

export function mount(root, { packetBuild, packetFields, packetFieldNames, packetChecks, packetProblem }) {
  const kind = choice(root, "Packet", KINDS, "udp", () => {
    text.value = CONTENT[kind.value];
    [from.value, to.value] = PORTS[kind.value];
    for (const port of [from, to]) port.input.disabled = kind.value === "ping";
    build();
  });
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "The bytes of the frame, colored by header");
  const side = h("div");
  split.append(side);
  const title = h("h3", { "data-value": "field" });
  const meaning = h("p", { "data-value": "meaning" });
  meaning.style.minHeight = "4.2em";
  const bits = h("div", { class: "bit-row wrap bits", role: "group", "aria-label": "Bits of the field. Press one to turn it around" });
  const hint = h("p", { class: "caption" });
  side.append(title, meaning, bits, hint);
  legend(root, [["muted", "Ethernet"], ["s1", "IPv4"], ["s2", "UDP, TCP or ICMP"], ["s3", "Data"], ["bad", "Changed bit"]]);
  const steps = player(root, { label: "Field", interval: 1.6, onChange: (step) => select(step) });
  const checks = readouts(root, { length: "Length", ethernet: "Frame check", ipv4: "IPv4 checksum", inner: "UDP checksum" });
  const innerName = root.querySelector('[data-value="inner"]').previousElementSibling;
  const say = caption(root);
  const bar = controls(root);
  const text = field(bar, "Text", CONTENT.udp, () => build(), { wide: true, max: 48 });
  const source = field(bar, "From address", "192.0.2.10", () => build());
  const destination = field(bar, "To address", "198.51.100.7", () => build());
  const from = field(bar, "From port", "49152", () => build(), { max: 5 });
  const to = field(bar, "To port", "7", () => build(), { max: 5 });
  const life = bar.slider("Time to live", { min: 1, max: 255, value: 64 }, () => build());
  bar.button("Repair the bits", () => {
    changed = original.slice();
    show();
  });
  const complain = problem(root);

  const view = new View(canvas, { flat: true });
  let [original, changed] = [new Uint8Array(), new Uint8Array()];
  let fields = [];
  let byte = 0;
  let dirty = true;

  const readPort = (input) => {
    const good = /^\d{1,5}$/.test(input.value) && Number(input.value) < 65536;
    input.fail(!good);
    if (!good) throw new Error("A port is a number from 0 to 65535.");
    return Number(input.value);
  };

  function build() {
    try {
      const ports = [readPort(from), readPort(to)];
      original = packetBuild(kind.value, source.value, destination.value, ...ports, life.value, text.value);
    } catch (error) {
      complain(error.message ?? String(error));
      return;
    }
    complain("");
    changed = original.slice();
    const flat = packetFields(original);
    fields = packetFieldNames(original).map((name, i) => ({ name, layer: flat[3 * i], start: flat[3 * i + 1], bits: flat[3 * i + 2] }));
    innerName.textContent = `${INNER[kind.value]} checksum`;
    fit();
    steps.setMax(fields.length, Math.min(steps.step, fields.length));
    show();
  }

  /** The field of the current step. Step 0 shows the whole frame. */
  const current = () => fields[steps.step - 1];

  function select(step) {
    byte = (fields[step - 1]?.start ?? 0) >> 3;
    show();
  }

  /** The bits to show: all of a short field, or one byte of a long one. */
  function range() {
    const f = current();
    if (f.bits <= 32) return [f.start, f.bits];
    return [8 * byte, 8];
  }

  const bitAt = (bytes, i) => (bytes[i >> 3] >> (7 - (i & 7))) & 1;

  function show() {
    dirty = true;
    if (!fields.length) return;
    test();
    const f = current();
    if (!f) {
      title.textContent = "The whole frame";
      const data = fields.filter((g) => g.layer === 3).reduce((sum, g) => sum + g.bits / 8, 0);
      meaning.textContent = `${changed.length} bytes, and ${data} of them are the data. All others help it to arrive.`;
      bits.replaceChildren();
      hint.textContent = "Go to the next field, or click a byte.";
      return;
    }
    const bytes = Array.from(changed.slice(f.start >> 3, (f.start + f.bits + 7) >> 3));
    let value = 0;
    for (let i = f.start; i < f.start + Math.min(f.bits, 48); i++) value = 2 * value + bitAt(changed, i);
    title.textContent = f.name;
    meaning.textContent = MEANING[f.name]?.(value, bytes, f.layer, kind.value) ?? "";

    const [start, count] = range();
    const active = [...bits.querySelectorAll("button")].indexOf(document.activeElement);
    // The bits of one byte stay together when a line is full.
    const bytesOfBits = new Map();
    for (let i = 0; i < count; i++) {
      const at = start + i;
      const wrong = bitAt(changed, at) !== bitAt(original, at);
      const button = h("button", { type: "button", class: wrong ? "changed" : "", "aria-pressed": String(wrong), "aria-label": `Bit ${i + 1} of ${count} is ${bitAt(changed, at)}`, onclick: () => turn(at) }, String(bitAt(changed, at)));
      button.style.background = `var(--${LAYERS[f.layer]})`;
      if (!bytesOfBits.has(at >> 3)) bytesOfBits.set(at >> 3, h("span", { class: "bit-row" }));
      bytesOfBits.get(at >> 3).append(button);
    }
    bits.replaceChildren(...bytesOfBits.values());
    bits.querySelectorAll("button")[active]?.focus();
    hint.textContent = count < f.bits ? `Byte ${byte} of the frame. Click another one in the picture.` : "Click a bit to turn it around.";
  }

  /** Writes which checks still match. */
  function test() {
    const [ethernet, ipv4, inner] = packetChecks(original, changed);
    const word = (good) => (good ? "matches" : "wrong");
    checks.set({ length: `${changed.length} bytes`, ethernet: word(ethernet), ipv4: word(ipv4), inner: word(inner) });
    for (const [name, good] of Object.entries({ ethernet, ipv4, inner })) root.querySelector(`[data-value="${name}"]`).style.color = good ? "" : "var(--bad)";
    say(explain(ipv4, inner));
  }

  function explain(ipv4, inner) {
    const wrong = [];
    for (let i = 0; i < 8 * original.length; i++) if (bitAt(original, i) !== bitAt(changed, i)) wrong.push(i);
    if (!wrong.length) return "All checks match. Click a bit of a field to turn it around, and see which check notices.";
    const names = [...new Set(wrong.map((i) => fields.find((f) => i < f.start + f.bits).name))];
    const what = `${wrong.length === 1 ? "One bit is" : `${wrong.length} bits are`} wrong, in: ${names.join(", ")}.`;
    const parser = packetProblem(changed);
    if (!ipv4 || !inner) return `${what} The frame check notices it. Without that, the program that reads the packet says: “${parser || "everything is fine"}”.`;
    return `${what} Only the frame check notices it. It ends at the next router, which makes a new frame.`;
  }

  function turn(at) {
    changed[at >> 3] ^= 0x80 >> (at & 7);
    steps.go(steps.step);
  }

  /** Columns, corner and size of the cells. In a higher canvas, the rows are higher and in the middle. */
  function layout() {
    const columns = canvas.clientWidth >= 520 ? 16 : 8;
    const rows = Math.ceil(changed.length / columns);
    const left = 30;
    const height = Math.max(ROW, Math.min(56, (canvas.clientHeight - 16) / rows));
    return { columns, rows, left, top: Math.max(7, (canvas.clientHeight - rows * height) / 2), w: (canvas.clientWidth - left - 10) / columns, height };
  }

  /** The canvas is as high as its rows. */
  function fit() {
    canvas.style.height = `${layout().rows * ROW + 16}px`;
  }
  new ResizeObserver(fit).observe(canvas);

  canvas.style.cursor = "pointer";
  canvas.addEventListener("pointerdown", (event) => {
    const [x, y] = place(event, canvas);
    const { columns, left, top, w, height } = layout();
    const [column, row] = [Math.floor((x - left) / w), Math.floor((y - top) / height)];
    const at = row * columns + column;
    if (column < 0 || column >= columns || at < 0 || at >= changed.length) return;
    // The second half of a byte can belong to the next field.
    const bit = 8 * at + ((x - left) / w - column > 0.5 ? 4 : 0);
    steps.go(fields.findIndex((f) => bit < f.start + f.bits) + 1);
    byte = at;
    show();
  });

  function draw() {
    const c = view.context;
    const { columns, left, top, w, height } = layout();
    const f = current();
    view.clear();
    for (let i = 0; i < changed.length; i++) {
      const [x, y] = [left + (i % columns) * w, top + Math.floor(i / columns) * height];
      if (i % columns === 0) write(c, String(i), left - 6, y + height / 2, { size: 11, align: "right", color: colors.muted, weight: 400 });
      const inside = fields.filter((g) => g.start < 8 * i + 8 && g.start + g.bits > 8 * i);
      const color = colors[LAYERS[inside[0].layer]];
      const on = inside.includes(f);
      box(c, x + 1, y + 1, w - 2, height - 2, { fill: on ? color : fade(color, 0.2), radius: 3 });
      if (on && inside.length > 1) {
        // Only a part of the byte belongs to the field.
        const [from, until] = [Math.max(f.start, 8 * i) - 8 * i, Math.min(f.start + f.bits, 8 * i + 8) - 8 * i];
        box(c, x + 1, y + 1, w - 2, height - 2, { fill: mix(color, colors.stage, 0.55), radius: 3 });
        c.fillStyle = color;
        c.fillRect(x + 1 + ((w - 2) * from) / 8, y + 1, ((w - 2) * (until - from)) / 8, height - 2);
      }
      const wrong = changed[i] !== original[i];
      if (wrong) box(c, x + 2, y + 2, w - 4, height - 4, { stroke: colors.bad, width: 3, radius: 3 });
      write(c, hexByte(changed[i]), x + w / 2, y + height / 2 + 0.5, { mono: true, size: Math.min(14, 0.42 * w + 3), color: on ? "#ffffff" : colors.ink });
    }
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
