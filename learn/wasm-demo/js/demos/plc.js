// A controller runs a motor, a conveyor or a pump. Its ladder diagram shows where the power goes.

import { View, colors, fade } from "../view.js";
import { label } from "../plot.js";
import { drawLadder, holdable, ladderHeight, readProgram } from "../ladder.js";
import { caption, choice, controls, h, stage } from "../ui.js";

const SCAN = 10; // milliseconds
const MACHINES = {
  motor: { name: "Motor", buttons: true, text: "Start turns the motor on, and then the motor bit holds itself on: you can let go of the button. The lamp waits until the motor ran for 2 seconds." },
  conveyor: { name: "Conveyor", buttons: true, text: "The beam below the belt counts the boxes. After the fourth one, the belt stops for 1.5 seconds, and a new carton comes." },
  tank: { name: "Water tank", buttons: false, text: "Below the low sensor, the pump turns on. It runs until the water reaches the high sensor. If the water stays low for 3 seconds, the alarm goes on." },
};

export function mount(root, { PlcMachine }) {
  const kind = choice(root, "Machine", Object.entries(MACHINES).map(([id, { name }]) => [id, name]), "conveyor", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const scene = new View(stage(left, "The machine"), { flat: true });
  const table = h("table", { class: "shares" });
  const ladder = new View(stage(right, "The ladder diagram, with the power in green"), { flat: true });
  const say = caption(root);

  const bar = controls(root);
  const waits = () => !running;
  const start = bar.button("Start", () => {});
  const stop = bar.button("Stop", () => {});
  const broken = bar.toggle("Cut the wire of the stop button", false, () => stopWire(true));
  const taken = bar.slider("Water that people use", { min: 0, max: 100, value: 30, format: (v) => `${v}%` }, (v) => machine.take(v / 100));
  const clock = controls(root);
  const run = clock.button("Pause", () => {
    running = !running;
    run.textContent = running ? "Pause" : "Go on";
    once.disabled = running;
    dirty = true;
  });
  const once = clock.button("One scan", () => scan());
  once.disabled = true;
  right.append(table);

  let machine = null;
  let program = [];
  let names = [];
  let scans = 0;
  let running = true;
  let wait = 0;
  let dirty = true;

  const change = (input, on) => {
    machine?.wire(input, on);
    dirty = true;
  };
  const stopWire = (on) => change(1, on && !broken.checked);
  const buttons = [
    holdable(start, { wire: (on) => change(0, on), waits }),
    holdable(stop, { wire: stopWire, rest: true, waits }),
  ];

  function load() {
    machine?.free();
    machine = new PlcMachine(kind.value);
    program = readProgram(machine.program());
    names = machine.names();
    scans = 0;
    const own = MACHINES[kind.value];
    for (const el of [start, stop, broken.closest(".control")]) el.hidden = !own.buttons;
    taken.input.closest(".control").hidden = own.buttons;
    broken.checked = false;
    if (own.buttons) {
      stopWire(true);
      buttons[0].press(); // somebody already pressed start
    } else {
      machine.take(taken.value / 100);
    }
    ladder.canvas.style.height = `${ladderHeight(program)}px`;
    say(own.text);
    dirty = true;
  }

  function scan() {
    machine.scan(SCAN);
    scans += 1;
    if (MACHINES[kind.value].buttons) buttons.forEach((b) => b.scanned());
    dirty = true;
  }

  function draw() {
    const bits = machine.bits();
    const wires = machine.wires();
    const on = (name) => bits[names.indexOf(name)] === 1;
    drawLadder(ladder, program, { on, powers: machine.powers(), values: machine.values() });
    scene.clear();
    SCENES[kind.value](scene, machine.plant(), on);
    const lamp = (live) => h("i", { class: live ? "lamp on" : "lamp" });
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", {}, `Scan ${scans.toLocaleString("en-US")}`), h("th", {}, "Wire"), h("th", {}, "Memory"))),
      h("tbody", {}, ...names.map((name, i) => h("tr", {},
        h("th", { scope: "row" }, name),
        h("td", {}, i < wires.length ? h("span", {}, lamp(wires[i]), wires[i] ? "on" : "off") : ""),
        h("td", { "data-value": `bit-${name}` }, lamp(bits[i]), bits[i] ? "on" : "off")))));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (running) {
        wait = Math.min(100, wait + 1000 * dt);
        for (; wait >= SCAN; wait -= SCAN) scan();
      }
      if (dirty || scene.dirty || ladder.dirty) draw();
      dirty = scene.dirty = ladder.dirty = false;
    },
  };
}

/** Drawing in units of the machine, with the origin at `x`, `y` in pixels. */
function tools(view, x, y, scale) {
  const c = view.context;
  const at = ([u, v]) => [x + u * scale, y - v * scale];
  return {
    box([u, v], wide, tall, fill, stroke) {
      const [px, py] = at([u, v]);
      c.beginPath();
      c.rect(px, py, wide * scale, -tall * scale);
      if (fill) (c.fillStyle = fill), c.fill();
      if (stroke) (c.strokeStyle = stroke), (c.lineWidth = 2), c.stroke();
    },
    disk([u, v], r, fill, stroke, width = 2) {
      c.beginPath();
      c.arc(...at([u, v]), r * scale, 0, 7);
      if (fill) (c.fillStyle = fill), c.fill();
      if (stroke) (c.strokeStyle = stroke), (c.lineWidth = width), c.stroke();
    },
    line(points, color, width = 2, dash = []) {
      c.beginPath();
      points.forEach((p, i) => (i ? c.lineTo(...at(p)) : c.moveTo(...at(p))));
      c.setLineDash(dash);
      c.strokeStyle = color;
      c.lineWidth = width;
      c.stroke();
      c.setLineDash([]);
    },
    text([u, v], content, options) {
      label(c, ...at([u, v]), content, { align: "center", ...options });
    },
  };
}

const lampColor = (live, color = "good") => (live ? colors[color] : fade(colors.muted, 0.3));

const SCENES = {
  motor(view, [speed, angle], on) {
    const s = Math.min(view.width / 4.4, view.height / 3.4);
    const t = tools(view, view.width / 2, view.height / 2, s);
    t.box([-1.5, -0.75], 1.7, 1.5, fade(colors.shape, 0.6), colors.ink);
    for (let i = 0; i < 6; i++) t.line([[-1.35 + 0.28 * i, -0.6], [-1.35 + 0.28 * i, 0.6]], colors.muted, 1.5);
    t.box([-1.3, -1], 0.4, 0.25, colors.muted);
    t.box([-0.4, -1], 0.4, 0.25, colors.muted);
    t.box([0.2, -0.08], 0.35, 0.16, colors.ink);
    t.disk([1.15, 0], 0.72, fade(colors.s1, 0.25), colors.s1, 3);
    for (let i = 0; i < 4; i++) {
      const a = -2 * Math.PI * (angle + i / 4);
      t.line([[1.15, 0], [1.15 + 0.68 * Math.cos(a), 0.68 * Math.sin(a)]], i ? colors.s1 : colors.s2, i ? 4 : 7);
    }
    t.disk([1.15, 0], 0.12, colors.ink);
    t.disk([-1.2, 1.2], 0.16, lampColor(on("Motor")), colors.muted);
    t.text([-0.68, 1.13], "Motor", { align: "center" });
    t.disk([0.2, 1.2], 0.16, lampColor(on("Ready")), colors.muted);
    t.text([0.72, 1.13], "Ready", { align: "center" });
    t.text([0, -1.4], `Speed ${Math.round(100 * speed)}%`, { color: colors.muted, light: true });
  },

  conveyor(view, [way, inside, shift, ...places], on) {
    const s = Math.min(view.width / 5.1, view.height / 3.6);
    const t = tools(view, view.width / 2 - 2.2 * s, view.height / 2 - 0.2 * s, s);
    // The belt with its rollers. A mark on each roller shows whether it turns.
    t.line([[0, 0], [3, 0]], colors.ink, 4);
    t.line([[0, -0.4], [3, -0.4]], colors.ink, 4);
    for (let i = 0; i <= 4; i++) {
      const [x, a] = [0.75 * i, -way / 0.2];
      t.disk([x, -0.2], 0.2, fade(colors.shape, 0.7), colors.ink);
      t.line([[x, -0.2], [x + 0.17 * Math.cos(a), -0.2 + 0.17 * Math.sin(a)]], colors.ink, 2);
    }
    t.line([[0.4, -0.5], [0.4, -1.75]], colors.muted, 4);
    t.line([[2.6, -0.5], [2.6, -1.75]], colors.muted, 4);
    t.line([[-0.3, -1.75], [4.7, -1.75]], colors.line, 2);
    // The beam is above the carton.
    t.line([[2.95, -0.55], [4.05, -0.55]], on("Beam") ? colors.s2 : fade(colors.s2, 0.45), on("Beam") ? 3 : 1.5, [5, 4]);
    t.disk([4.12, -0.55], 0.08, lampColor(on("Beam"), "s2"), colors.muted);
    const carton = (x, count, alpha) => {
      const paint = fade(colors.shape, alpha);
      for (let i = 0; i < count; i++) t.box([x + 0.1 + 0.4 * (i % 2), -1.7 + 0.36 * Math.floor(i / 2)], 0.32, 0.32, fade(colors.s1, alpha), colors.stage);
      t.box([x, -1.72], 0.95, 0.75, paint, colors.ink);
    };
    if (shift === 0) carton(3.02, inside, 0.35);
    else if (shift < 0.5) carton(3.02 + 3.4 * shift, inside, 0.35);
    else carton(3.02 + 3.4 * (1 - shift), 0, 0.35);
    for (let i = 0; i < places.length; i += 2) t.box([places[i] - 0.16, places[i + 1] + 0.02], 0.32, 0.32, colors.s1, colors.stage);
    t.disk([0.2, 1.1], 0.12, lampColor(on("Belt")), colors.muted);
    t.text([0.62, 1.04], "Belt");
    t.disk([1.6, 1.1], 0.12, lampColor(on("Full"), "s2"), colors.muted);
    t.text([2.02, 1.04], "Full");
  },

  tank(view, [level], on) {
    const s = Math.min(view.width / 4.6, view.height / 3.4);
    const t = tools(view, view.width / 2 - 0.9 * s, view.height / 2 - 1.1 * s, s);
    t.box([0, 0], 1.8, 2 * level, fade(colors.s1, 0.55));
    t.line([[0, 2.2], [0, 0], [1.8, 0], [1.8, 2.2]], colors.ink, 4);
    for (const [name, height] of [["Low", 0.25], ["High", 0.8]]) {
      t.line([[1.8, 2 * height], [2.1, 2 * height]], colors.muted, 3);
      t.disk([2.18, 2 * height], 0.1, lampColor(on(name)), colors.muted);
      t.text([2.4, 2 * height - 0.05], name, { align: "left" });
    }
    // The pump lifts water into the tank, and a pipe below takes it out.
    t.line([[-1.2, 0.3], [-0.75, 0.3], [-0.75, 2.35], [0.3, 2.35], [0.3, 2.2]], on("Pump") ? colors.s1 : colors.muted, 6);
    if (on("Pump")) t.line([[0.3, 2.2], [0.3, 2 * level]], fade(colors.s1, 0.7), 5);
    t.disk([-0.75, 0.75], 0.28, on("Pump") ? colors.s1 : colors.stage, colors.ink);
    t.text([-0.75, 0.26 - 0.2], "Pump");
    t.line([[1.2, 0], [1.2, -0.3], [2.6, -0.3]], level > 0 ? colors.s1 : colors.muted, 6);
    t.disk([2.3, 2.35], 0.13, lampColor(on("Alarm"), "bad"), colors.muted);
    t.text([2.5, 2.3], "Alarm", { align: "left" });
    t.text([0.9, 2 * level + (level > 0.12 ? -0.2 : 0.1)], `${Math.round(100 * level)}%`);
  },
};
