// The four scenes of the render demo, one per address: ./, #allshapes, #curves and #aabb2d.

import { connectChoice, start3d } from "../demos/js/view3d.js";

const at = (id) => document.getElementById(id);

// The colors are those of `SHAPE_COLORS` in render/src/demo.rs.
const SCENES = {
  default: {
    name: "Scene editor",
    about: "Add shapes, move them, turn them.",
    how: "Each shape has a place, a rotation and a size, which make one 4 × 4 matrix. The graphics card multiplies every corner of the shape with it, then with the camera. A click works backwards: it sends a ray from the camera through the mouse and selects the first shape that it hits.",
  },
  allshapes: {
    name: "All shapes",
    about: "Everything that the renderer can draw.",
    legend: [["#408cff", "Cubes"], ["#ff8c33", "Tetrahedron and ring"], ["#33bf8c", "Cylinder and vase"], ["#f26680", "Ball and pawn"], ["#a680f2", "Cone and square"], ["#f2cc4d", "Capsule and triangle"], ["#dae0e7", "Curves"]],
    how: "Each shape is a list of triangles, and each corner knows the direction of the surface. The light comes from a photo of all directions: its average gives the soft light, its sharp parts give the reflections, and its sun throws the shadows. The stones of the floor are flat. For each pixel, the graphics card follows the view through a picture of heights until it meets a stone. That is called parallax mapping.",
  },
  curves: {
    name: "Curves",
    about: "Four ways to describe a curve with a few points.",
    legend: [["#f26680", "B-spline"], ["#33bf8c", "Hermite"], ["#ff8c33", "Bézier"], ["#408cff", "Straight line"]],
    how: "A Bézier curve starts at its first point, ends at its last one and is pulled towards the two in between. A Hermite curve gets two end points and the direction at each. A B-spline is only pulled by its four points and touches none of them, which makes long chains of them very smooth.",
  },
  aabb2d: {
    name: "Boxes around circles",
    group: "collision",
    about: "The quick test that comes before the exact one.",
    legend: [["#f26680", "The boxes overlap"], ["#33bf8c", "They do not"], ["#f2cc4d", "Box around both"], ["#408cff", "Loose box with the small circle inside"], ["#a680f2", "The small circle left the loose box"]],
    how: "Two boxes overlap if they overlap from left to right and from bottom to top. That takes four comparisons, so it is a cheap first question. The loose box is larger than needed. As long as the small circle stays inside it, a tree of boxes does not have to be updated.",
  },
};

const scene = () => (SCENES[location.hash.slice(1)] ? location.hash.slice(1) : "default");

/** Changes the text of the page. */
function describe(id) {
  const { name, about, how, group = "scenes", legend = [] } = SCENES[id];
  document.title = `3D: ${name}`;
  at("name").textContent = name;
  at("about").textContent = about;
  at("how").textContent = how;
  at("back").href = `../index.html#${group}`;
  at("legend").replaceChildren(...legend.map(([color, text]) => {
    const item = document.createElement("li");
    const dot = document.createElement("i");
    dot.style.background = color;
    item.append(dot, text);
    return item;
  }));
  for (const part of document.querySelectorAll("[data-only]")) part.hidden = part.dataset.only !== id;
}

const DEGREES = 180 / Math.PI;
/** Rows of numbers: name, function that reads them, function that sets them, and the unit. */
const FIELDS = [
  ["Position", "get_selected_entity_local_position", "set_entity_local_position", 1, 0.1],
  ["Rotation (°)", "get_selected_entity_local_rotation", "set_entity_local_rotation", DEGREES, 5],
  ["Size", "get_selected_entity_local_scale", "set_entity_local_scale", 1, 0.1],
];

/** Builds the number fields and returns a function that shows the values of the selected shape. */
function connectFields(demo, selected) {
  const rows = FIELDS.map(([name, read, write, unit, step]) => {
    const label = document.createElement("span");
    label.textContent = name;
    const inputs = ["x", "y", "z"].map((axis) => {
      const input = document.createElement("input");
      Object.assign(input, { type: "number", step, ariaLabel: `${name} ${axis}` });
      return input;
    });
    const send = () => {
      const values = inputs.map((input) => Number(input.value) / unit);
      const id = selected();
      if (id !== null && inputs.every((input) => input.value !== "") && values.every(Number.isFinite)) demo[write](id, ...values);
    };
    inputs.forEach((input) => input.addEventListener("change", send));
    at("fields").append(label, ...inputs);
    return { read, unit, inputs };
  });
  return () => {
    for (const { read, unit, inputs } of rows) {
      const values = demo[read]().split(",").map((v) => Number(v) * unit);
      const known = selected() !== null && values.length === 3;
      const typing = inputs.includes(document.activeElement);
      inputs.forEach((input, i) => {
        input.disabled = !known;
        if (!typing) input.value = known ? String(Number(values[i].toFixed(2))) : "";
      });
    }
  };
}

describe(scene());
const demo = await start3d(new URL("./pkg/render_wasm.js", import.meta.url).href);
if (demo) {
  if (scene() !== "default") demo.set_demo(scene());
  addEventListener("hashchange", () => {
    describe(scene());
    demo.set_demo(scene());
  });

  const none = demo.get_no_entity();
  const selected = () => {
    const id = demo.get_selected_entity();
    return id === none || id === 0 ? null : id;
  };
  const markHandles = connectChoice(at("handles"), (mode) => demo.set_gizmo_mode(mode));
  at("add").addEventListener("click", ({ target }) => {
    const button = target.closest("button");
    if (button) demo.add_entity(button.value);
  });
  at("remove").addEventListener("click", () => demo.remove_selected_entity());
  at("material").addEventListener("change", () => {
    if (selected() !== null) demo.set_entity_material(selected(), at("material").value);
  });
  at("list").addEventListener("click", ({ target }) => {
    const line = target.closest("[data-id]");
    if (line) demo.set_selected_entity(Number(line.dataset.id));
  });
  const showFields = connectFields(demo, selected);

  let shown = "";
  setInterval(() => {
    const id = selected();
    markHandles(demo.get_gizmo_mode());
    at("remove").disabled = id === null;
    showFields();
    if (at("numbers").open) {
      const names = demo.get_material_names().split("\n").filter(Boolean);
      if (at("material").length !== names.length + 1) {
        at("material").replaceChildren(new Option("Its own color", ""), ...names.map((name) => new Option(name, name)));
      }
      at("material").disabled = id === null;
    }
    const tree = demo.get_primitive_tree();
    if (at("list-panel").open && shown !== `${id} ${tree}`) {
      shown = `${id} ${tree}`;
      at("list").replaceChildren(...tree.split("\n").filter((line) => line.trim()).map((text) => {
        const number = text.match(/^\s*(\d+):/)?.[1];
        const line = document.createElement(number ? "button" : "span");
        line.className = "tree-line";
        line.textContent = text;
        if (number) Object.assign(line, { type: "button" }).dataset.id = number;
        if (number && Number(number) === id) line.setAttribute("aria-current", "true");
        return line;
      }));
    }
  }, 150);
}
