// Edit the text of a robot and see the robot change.

import { choice, controls, h } from "../ui.js";
import { robotEditor } from "../robot-editor.js";

const ROBOTS = [["arm", "Arm"], ["gripper", "Gripper"], ["rover", "Rover"]];
/** Positions at the start, in radians or meters. */
const POSES = {
  arm: { waist: -0.35, shoulder: 0.6, elbow: 1.1 },
  gripper: { left: 0.03, right: 0.03 },
  rover: { pan: 0.5, tilt: 0.2, front_left: 0.4, back_left: 0.4, front_right: 0.4, back_right: 0.4 },
};

/** The last block of a kind, from its first to its last tag. */
const lastBlock = (text, tag) => {
  const start = text.lastIndexOf(`<${tag} `);
  return [start, text.indexOf(`</${tag}>`, start) + tag.length + 3];
};

/** Each mistake changes the good text in one place. */
const MISTAKES = {
  none: ["No mistake", (text) => text],
  bracket: ["Forget a bracket", (text) => text.replace("</geometry>", "</geometry")],
  name: ["Misspell a link", (text) => text.replace(/<child link="(\w+)(\w)"\/>/, '<child link="$1"/>')],
  roots: ["Forget a joint", (text) => {
    const [start, end] = lastBlock(text, "joint");
    return `${text.slice(0, start).trimEnd()}${text.slice(end)}`;
  }],
  loop: ["Close a loop", (text) => {
    // The last link hangs on its parent. Now this parent hangs on the last link as well.
    const [parent, child] = ["parent", "child"].map((tag) => [...text.matchAll(new RegExp(`<${tag} link="(\\w+)"`, "g"))].at(-1)[1]);
    return text.replace(new RegExp(`<parent link="\\w+"/>(\\s*<child link="${parent}"/>)`), `<parent link="${child}"/>$1`);
  }],
  axis: ["Axis of length 0", (text) => text.replace(/<axis xyz="[^"]*"\/>/, '<axis xyz="0 0 0"/>')],
  limit: ["Forget the limits", (text) => text.replace(/\n *<limit [^\n]*/, "")],
  inertia: ["Impossible inertia", (text) => text.replace(/izz="[^"]*"/, 'izz="0.5"')],
};

export function mount(root, wasm) {
  const robot = choice(root, "Robot", ROBOTS, "arm", () => load());
  const editor = robotEditor(root, wasm, { label: "The robot as text. Change any number.", picture: "The robot that the text describes" });
  const bar = controls(root);
  const mistake = bar.select("Make a mistake", Object.entries(MISTAKES).map(([id, [name]]) => [id, name]), "none", () => load(true));
  const toggle = (label, key) => bar.toggle(label, false, (on) => {
    editor.show[key] = on;
    editor.view.dirty = true;
  });
  toggle("Frames", "frames");
  toggle("Centers of mass", "masses");
  toggle("Collision forms", "collision");
  bar.button("Load the text again", () => {
    mistake.value = "none";
    load();
  });
  root.append(h("h3", {}, "The tree of links and joints"), editor.tree);

  function load(keep = false) {
    if (!keep) mistake.value = "none";
    editor.load(MISTAKES[mistake.value][1](wasm.urdfExample(robot.value)), { keep, positions: POSES[robot.value] });
  }

  load();
  return {
    redraw: editor.draw,
    frame() {
      if (editor.view.dirty) editor.draw();
      editor.view.dirty = false;
    },
  };
}
