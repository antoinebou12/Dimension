// The tree of a model from distance fields: its nodes, its examples, and the panel that edits it.

import { icon, iconButton } from "./icons.js";
import { controls, h } from "./ui.js";

const size = (name, value, max = 1.2) => ({ name, value, min: 0.02, max, step: 0.01, unit: " m" });
const place = (name) => ({ name, value: 0, min: -1.2, max: 1.2, step: 0.01, unit: " m" });
const angle = (name, value = 0, most = 180) => ({ name, value, min: -most, max: most, step: 1, unit: "°" });
const melt = { name: "Melt", value: 0, min: 0, max: 0.8, step: 0.01, unit: " m" };

/** In the order of `Op::ALL` in Rust. The first five are shapes. */
export const OPS = {
  ball: { name: "Ball", icon: "sphere", numbers: [size("Radius", 0.5)] },
  box: { name: "Box", icon: "box", numbers: [size("Half width", 0.45), size("Half height", 0.45), size("Half depth", 0.45), { ...size("Round edges", 0.03, 0.6), min: 0 }] },
  cylinder: { name: "Cylinder", icon: "cylinder", numbers: [size("Radius", 0.3), size("Half height", 0.6)] },
  ring: { name: "Ring", icon: "ring", numbers: [size("Radius", 0.5), size("Tube", 0.12, 0.6)] },
  capsule: { name: "Capsule", icon: "capsule", numbers: [size("Half length", 0.4), size("Radius", 0.2)] },
  union: { name: "Join", icon: "join", numbers: [melt], text: "Join: the smaller distance wins. With a melt, both shapes flow into each other." },
  intersection: { name: "Overlap", icon: "overlap", numbers: [melt], text: "Overlap: the larger distance wins, so only what is in all shapes stays." },
  difference: { name: "Cut", icon: "subtract", numbers: [melt], text: "Cut: the first shape without the others. A cut is an overlap with the shape turned inside out." },
  move: { name: "Move", icon: "move", numbers: [place("Right"), place("Up"), place("Front")], text: "Move: ask for the distance at a place that is moved the other way." },
  turn: { name: "Turn", icon: "turn", numbers: [angle("Around x"), angle("Around y"), angle("Around z")], text: "Turn: ask at a place that is turned the other way." },
  repeat: { name: "Repeat", icon: "repeat", numbers: [{ ...size("Step right", 0.6, 1.5), min: 0 }, { ...size("Step front", 0.6, 1.5), min: 0 }, { name: "Copies on each side", value: 1, min: 0, max: 4, step: 1, unit: "" }], text: "Repeat: fold space, so that every copy asks the same shape. A hundred copies cost as much as one." },
  twist: { name: "Twist", icon: "twist", numbers: [{ ...angle("Per meter", 90, 360) }], text: "Twist: turn each height by another angle. This stretches space, so the rays have to be more careful." },
  round: { name: "Round", icon: "rounded", numbers: [{ ...size("Grow", 0.06, 0.4), min: 0 }], text: "Round: take a little off the distance. The surface moves out, and all edges get round." },
  onion: { name: "Shell", icon: "shell", numbers: [size("Thickness", 0.06, 0.4)], text: "Shell: forget the sign of the distance. Only a skin around the old surface is left. Cut the model open to see it." },
};
const CODES = Object.keys(OPS);
export const isShape = (node) => CODES.indexOf(node.op) < 5;
const combines = (op) => ["union", "intersection", "difference"].includes(op);
/** Red, green and blue as parts of the light. */
const PAINTS = { blue: [0.06, 0.24, 0.66], orange: [0.85, 0.28, 0.05], green: [0.06, 0.42, 0.24], white: [0.72, 0.7, 0.66], yellow: [0.9, 0.55, 0.08], red: [0.62, 0.06, 0.07] };

const shape = (op, numbers, at = [0, 0, 0], paint = "blue") => ({ op, numbers, at, paint, children: [] });
const node = (op, numbers, ...children) => ({ op, numbers, children });
const make = (op) => (CODES.indexOf(op) < 5 ? shape(op, OPS[op].numbers.map((n) => n.value)) : node(op, OPS[op].numbers.map((n) => n.value)));

const hole = (paint = "orange") => shape("cylinder", [0.36, 1.1], [0, 0, 0], paint);
export const EXAMPLES = {
  mug: ["Mug", () => node("difference", [0.03],
    node("union", [0.1],
      shape("cylinder", [0.55, 0.7], [-0.15, -0.3, 0], "white"),
      node("move", [0.42, -0.28, 0], node("turn", [90, 0, 0], shape("ring", [0.36, 0.085], [0, 0, 0], "white")))),
    shape("cylinder", [0.46, 0.7], [-0.15, -0.18, 0], "red"))],
  dice: ["Three holes", () => node("difference", [0],
    node("intersection", [0], shape("box", [0.62, 0.62, 0.62, 0]), shape("ball", [0.83], [0, 0, 0], "white")),
    hole(), node("turn", [90, 0, 0], hole()), node("turn", [0, 0, 90], hole()))],
  melted: ["Melted", () => node("union", [0.35],
    shape("ball", [0.42], [-0.55, 0.05, 0.1], "orange"), shape("box", [0.36, 0.36, 0.36, 0.05], [0.45, -0.3, 0]), shape("ring", [0.42, 0.1], [0.05, 0.42, 0], "green"))],
  tower: ["Twisted", () => node("union", [0.04],
    node("twist", [75], node("difference", [0.02], shape("box", [0.4, 0.95, 0.4, 0.05], [0, 0, 0], "yellow"), node("repeat", [0.8, 0.8, 1], shape("cylinder", [0.2, 1.1], [0.4, 0, 0.4], "red")))),
    shape("cylinder", [0.72, 0.07], [0, -0.95, 0], "white"))],
  columns: ["Repeated", () => node("union", [0.05],
    node("repeat", [0.56, 0.7, 1], shape("cylinder", [0.11, 0.7], [0, -0.1, 0], "white"), shape("box", [0.17, 0.05, 0.17, 0.02], [0, 0.6, 0], "yellow")),
    shape("box", [0.95, 0.08, 0.95, 0.02], [0, -0.92, 0], "white"), shape("box", [0.95, 0.09, 0.95, 0.02], [0, 0.74, 0], "white"))],
  shells: ["Shells", () => node("onion", [0.07], node("onion", [0.3], node("union", [0.3], shape("ball", [0.62], [0, -0.1, 0], "orange"), shape("ball", [0.36], [0.35, 0.5, 0], "yellow"))))],
};

/** The flat list for `FieldModel`. */
export const flatten = ({ op, numbers, at, paint, children }) =>
  [CODES.indexOf(op), children.length, ...numbers, ...(at ? [...at, ...PAINTS[paint]] : []), ...children.flatMap(flatten)];

/** Nodes with their depth and their parent, from the top. */
export const walk = (root, depth = 0, parent = null) =>
  [{ node: root, depth, parent }, ...root.children.flatMap((child) => walk(child, depth + 1, root))];

/** Most nodes that Rust takes. */
const MOST = 20;

/**
 * The panel. `onChange()` runs after each change, and `onSay(text)` when there is something to explain.
 * `tree` and `selected` are the nodes.
 */
export class TreePanel {
  constructor(root, tree, { onChange, onSay }) {
    Object.assign(this, { tree, selected: tree, onChange, onSay, past: [] });
    const add = controls(root);
    add.row.classList.add("icon-row");
    add.row.prepend(h("span", {}, "Add"));
    const wrap = controls(root);
    wrap.row.classList.add("icon-row");
    wrap.row.prepend(h("span", {}, "Change"));
    for (const op of CODES) {
      iconButton(CODES.indexOf(op) < 5 ? add : wrap, OPS[op].icon, OPS[op].name, () => (CODES.indexOf(op) < 5 ? this.add(op) : this.wrap(op)));
    }
    const edit = controls(root);
    edit.row.classList.add("icon-row");
    iconButton(edit, "undo", "Undo", () => this.undo());
    this.paintButton = iconButton(edit, "paint", "Another color", () => {
      const names = Object.keys(PAINTS);
      this.change(() => (this.selected.paint = names[(names.indexOf(this.selected.paint) + 1) % names.length]));
    });
    this.trash = iconButton(edit, "trash", "Delete", () => this.remove());
    this.list = h("div", { class: "tree", role: "group", "aria-label": "The tree of the model" });
    this.sliders = h("div", { class: "node-numbers" });
    root.append(this.list, this.sliders);
    this.show();
  }

  load(tree) {
    this.past = [];
    this.tree = this.selected = tree;
    this.show();
    this.onChange();
  }

  /** Changes the tree and remembers the old one. */
  change(work) {
    this.past.push(JSON.stringify(this.tree));
    if (this.past.length > 50) this.past.shift();
    work();
    this.show();
    this.onChange();
  }

  undo() {
    const last = this.past.pop();
    if (!last) return;
    this.tree = this.selected = JSON.parse(last);
    this.show();
    this.onChange();
  }

  parentOf(node) {
    return walk(this.tree).find((entry) => entry.node === node)?.parent ?? null;
  }

  replace(old, next) {
    const parent = this.parentOf(old);
    if (parent) parent.children[parent.children.indexOf(old)] = next;
    else this.tree = next;
  }

  isFull() {
    if (walk(this.tree).length < MOST - 1) return false;
    this.onSay("The tree is full. Delete something first.");
    return true;
  }

  add(op) {
    if (this.isFull()) return;
    this.change(() => {
      const next = make(op);
      next.paint = Object.keys(PAINTS)[walk(this.tree).filter((entry) => isShape(entry.node)).length % 5];
      const { selected } = this;
      const parent = this.parentOf(selected);
      if (!isShape(selected)) selected.children.push(next);
      else if (parent) parent.children.splice(parent.children.indexOf(selected) + 1, 0, next);
      else {
        const both = make("union");
        both.children = [selected, next];
        this.tree = both;
      }
      this.selected = next;
    });
    this.onSay("The new shape is in the middle. Move it with the numbers, or drag its dot in the slice.");
  }

  wrap(op) {
    const { selected } = this;
    // Join, overlap and cut are three answers to the same question, so they replace each other.
    if (combines(op) && combines(selected.op)) this.change(() => (selected.op = op));
    else {
      if (this.isFull()) return;
      this.change(() => {
        const next = make(op);
        this.replace(selected, next);
        next.children = [selected];
        this.selected = next;
      });
    }
    this.onSay(OPS[op].text + (combines(op) && this.selected.children.length < 2 ? " Now add another shape." : ""));
  }

  remove() {
    const { selected } = this;
    const parent = this.parentOf(selected);
    const only = selected.children.length === 1 ? selected.children[0] : null;
    if (!parent && !only) return;
    this.change(() => {
      if (only) this.replace(selected, only);
      else parent.children.splice(parent.children.indexOf(selected), 1);
      this.selected = only ?? parent;
    });
  }

  show() {
    const { selected } = this;
    this.list.replaceChildren(...walk(this.tree).map(({ node, depth }) => {
      const swatch = node.paint ? h("i", { class: "key", style: `background: rgb(${PAINTS[node.paint].map((v) => Math.round(255 * v ** 0.6)).join(" ")})` }) : "";
      return h("button", {
        type: "button", class: "tree-line", style: `padding-left: ${0.4 + 1.1 * depth}rem`, "aria-current": node === selected && "true",
        onclick: () => {
          this.selected = node;
          this.show();
          if (OPS[node.op].text) this.onSay(OPS[node.op].text);
          this.onSelect?.();
        },
      }, icon(OPS[node.op].icon), ` ${OPS[node.op].name} `, swatch);
    }));
    this.paintButton.disabled = !isShape(selected);
    this.trash.disabled = selected === this.tree && selected.children.length !== 1;
    this.showNumbers();
  }

  showNumbers() {
    const { selected } = this;
    this.sliders.replaceChildren();
    const bar = controls(this.sliders);
    const slider = ({ name, unit, min, max, step }, list, i) => {
      let grabbed = false;
      const control = bar.slider(name, { min, max, step, value: list[i], format: (v) => `${step < 1 ? v.toFixed(2) : v}${unit}` }, (v) => {
        // One entry for undo for the whole way of the slider.
        if (!grabbed) this.past.push(JSON.stringify(this.tree));
        grabbed = true;
        list[i] = v;
        this.onChange();
      });
      control.input.addEventListener("change", () => (grabbed = false));
      return control;
    };
    OPS[selected.op].numbers.forEach((about, i) => slider(about, selected.numbers, i));
    this.places = selected.at ? ["Right", "Up", "Front"].map((name, i) => slider(place(name), selected.at, i)) : [];
  }

  /** Shapes that can be dragged in the slice: nothing above them bends or moves space. */
  free() {
    const out = [];
    const visit = (node) => {
      if (isShape(node)) out.push(node);
      else if (!["move", "turn", "repeat", "twist"].includes(node.op)) node.children.forEach(visit);
    };
    visit(this.tree);
    return out;
  }

  /** After a shape was dragged. */
  moved() {
    this.places.forEach((slider, i) => (slider.value = this.selected.at[i]));
    this.onChange();
  }
}
