// A lamp in URDF from nothing, one tag after the other.

import { caption, choice, controls } from "../ui.js";
import { robotEditor } from "../robot-editor.js";

/** The lines of the last step. Each one has the steps in which it is there. */
const LAMP = `
1-  |<robot name="lamp">
1-  |  <link name="base">
1-  |    <visual>
2-  |      <origin xyz="0 0 0.015"/>
1-  |      <geometry><cylinder radius="0.09" length="0.03"/></geometry>
2-  |      <material name="gray"><color rgba="0.55 0.6 0.66 1"/></material>
1-  |    </visual>
1-  |  </link>
3-  |
3-  |  <link name="pole">
3-  |    <visual>
3-  |      <origin xyz="0 0 0.2"/>
3-  |      <geometry><box size="0.02 0.02 0.4"/></geometry>
3-  |      <material name="blue"><color rgba="0.25 0.55 0.9 1"/></material>
3-  |    </visual>
5-  |    <inertial>
5-  |      <origin xyz="0 0 0.2"/>
5-  |      <mass value="0.3"/>
5-  |      <inertia ixx="0.00401" iyy="0.00401" izz="0.00002" ixy="0" ixz="0" iyz="0"/>
5-  |    </inertial>
3-  |  </link>
3-  |  <joint name="lean" type="revolute">
3-  |    <parent link="base"/>
3-  |    <child link="pole"/>
3-  |    <origin xyz="0 0 0.03"/>
3-  |    <axis xyz="0 1 0"/>
3-  |    <limit lower="-0.8" upper="0.8" effort="4" velocity="2"/>
5-  |    <dynamics damping="0.05" friction="0.3"/>
3-  |  </joint>
4-  |
4-  |  <link name="head">
4-  |    <visual>
4-  |      <origin xyz="0.05 0 0" rpy="0 1.5708 0"/>
4-  |      <geometry><cylinder radius="0.05" length="0.12"/></geometry>
4-  |      <material name="orange"><color rgba="0.93 0.5 0.2 1"/></material>
4-  |    </visual>
5-  |    <inertial>
5-  |      <origin xyz="0.05 0 0"/>
5-  |      <mass value="0.2"/>
5-  |      <inertia ixx="0.00025" iyy="0.000365" izz="0.000365" ixy="0" ixz="0" iyz="0"/>
5-  |    </inertial>
4-  |  </link>
4-  |  <joint name="nod" type="revolute">
4-  |    <parent link="pole"/>
4-  |    <child link="head"/>
4-  |    <origin xyz="0 0 0.4"/>
4-  |    <axis xyz="0 1 0"/>
4-  |    <limit lower="-1.2" upper="1.5" effort="2" velocity="3"/>
5-  |    <dynamics damping="0.02" friction="0.1"/>
4-  |  </joint>
1-  |</robot>`.trim().split("\n").map((line) => ({ from: Number(line[0]), text: line.slice(5) }));

const STEPS = [["0", "1. Base"], ["1", "2. Place and color"], ["2", "3. Pole"], ["3", "4. Head"], ["4", "5. Masses"]];
const TEXTS = [
  "Step 1: a robot with one link. Its form is a cylinder. The middle of the cylinder is at the origin of the link, so half of it is below the floor.",
  "Step 2: the origin moves the form up by half its height. Now the link stands on the floor. The material gives it a color.",
  "Step 3: a second link needs a joint that holds it. The origin of the joint is where the pole begins, and the pole turns around this point. Move the slider “lean”.",
  "Step 4: the head hangs on the pole. Its cylinder lies on its side, because rpy turns it by a quarter turn around y. If the pole leans, the head goes along.",
  "Step 5: masses, inertia, damping and friction. The picture stays the same, but a simulator needs these numbers to move the lamp.",
];

export function mount(root, wasm) {
  const steps = choice(root, "Step", STEPS, "0", (step) => load(Number(step)));
  const say = caption(root);
  const editor = robotEditor(root, wasm, { label: "Your robot. New lines are marked. You can change everything.", picture: "The lamp so far" });
  const bar = controls(root);
  bar.toggle("Frames", true, (on) => {
    editor.show.frames = on;
    editor.view.dirty = true;
  });
  editor.show.frames = true;

  function load(step) {
    const lines = LAMP.filter(({ from }) => from <= step + 1);
    const added = lines.flatMap(({ from }, i) => (from === step + 1 && step > 0 ? [i + 1] : []));
    // The joints keep their positions, but a larger robot needs another look.
    editor.load(lines.map(({ text }) => text).join("\n"), { added });
    say(TEXTS[step]);
  }

  load(Number(steps.value));
  return {
    redraw: editor.draw,
    frame() {
      if (editor.view.dirty) editor.draw();
      editor.view.dirty = false;
    },
  };
}
