// Guided Studio tutorial steps and dialog controller.

import { el } from "./dom.js";

export const TUTORIAL_STEPS = [
  {
    title: "1. Real Hierarchical Scene Tree",
    body: "The left panel organizes every object, light, camera, robot link, and joint as a real collapsible tree with SVG icons and branch connectors.",
    bullets: [
      "Top-level folders group Environment, Rigid Bodies, Lights & Cameras, Models & Soft Tets, Fluids/Springs/Rods, and Joints.",
      "URDF robots and USD assemblies nest child links right under their parent link.",
      "Use + Light, + Camera, + Stick Fig, or + Voxel CSG to author rich scenes fast.",
    ],
    actionLabel: "Load URDF tree",
    action: (ctx) => ctx.loadPreset("robot-arm"),
  },
  {
    title: "2. WebGL2 & WebGPU Viewport + Interactive Tools",
    body: "The viewport runs WebGPU when available (or WebGL2 fallback) with hardware depth testing and procedural bump textures generated in Rust.",
    bullets: [
      "Drag to orbit (3D), Shift+drag to pan, scroll to zoom, and click any body to select it.",
      "Use Drag 2D to grab and pull dynamic bodies live in 2D scenes.",
      "Use Path to add waypoints for the stiff URDF robot arm, or Cut to slice soft sheets and springs.",
    ],
    actionLabel: "Try 2D Drag Lab",
    action: (ctx) => { ctx.loadPreset("2d-playground"); ctx.setTool("drag"); },
  },
  {
    title: "3. Exact Transforms, Textures & Asymmetric Friction",
    body: "Select any item to edit exact coordinates, rotation, color, procedural texture, bump scale, and directional asymmetric friction.",
    bullets: [
      "Switch textures between noise, checker, wood, brick, and grid with live bump strength.",
      "Enable Asymmetric Friction to set separate forward (+X) and backward (-X) friction coefficients.",
      "Add placeable Lights and Cameras directly in the scene tree.",
    ],
    actionLabel: "Open Object tab",
    action: (ctx) => ctx.switchTab("object"),
  },
  {
    title: "4. Voxel CSG Booleans & Tetrahedralizer",
    body: "Build carved boolean solids using fast 16x16x16 voxel CSG, smooth them, or load STL/OBJ meshes and tetrahedralize them inside Studio.",
    bullets: [
      "Choose union, subtract, or intersect with smoothing passes.",
      "Click Convert to Soft Tet to turn any voxel CSG solid into deformable FEM jelly.",
      "Model & Tet also supports built-in Torus, L-Bracket, and binary/ASCII STL import.",
    ],
    actionLabel: "Load Voxel CSG",
    action: (ctx) => { ctx.loadPreset("voxel-booleans"); ctx.switchTab("object"); },
  },
  {
    title: "5. Solvers, Contact Clusters & Simulation Islands",
    body: "Compare six rigid solvers (soft-step, pbd, xpbd, avbd, cg, cr) and visualize live contact patches and simulation islands.",
    bullets: [
      "Toggle Self-Collisions and global Asymmetric Friction in Physics.",
      "Enable Contact Clusters and Simulation Islands in Render or View menu.",
    ],
    actionLabel: "Show Stack Islands",
    action: (ctx) => ctx.showStackIslands(),
  },
  {
    title: "6. Offline Mist Render & Exportable JSON",
    body: "Click Mist Render for a pure-Rust raytraced render with shadows, glossy reflections, bump textures, and exponential atmospheric mist.",
    bullets: [
      "Download PNG renders directly from the Offline Mist dialog.",
      "Export reusable .dimension.json files or copy static ?scene=... share links.",
      "Read window.DimensionStudio.getSchema() for software and MCP automation.",
    ],
    actionLabel: "Open Mist Render",
    action: (ctx) => ctx.openOfflineRender(),
  },
];

export function bindTutorialDialog(actions) {
  const dialog = document.getElementById("tutorial-dialog");
  let stepIndex = 0;

  function render() {
    const step = TUTORIAL_STEPS[stepIndex];
    document.getElementById("tutorial-progress").textContent = `Step ${stepIndex + 1} of ${TUTORIAL_STEPS.length}`;
    document.getElementById("tutorial-title").textContent = step.title;
    document.getElementById("tutorial-body").textContent = step.body;
    const list = document.getElementById("tutorial-bullets");
    list.replaceChildren(...step.bullets.map((b) => el("li", { text: b })));
    document.getElementById("tutorial-try").textContent = step.actionLabel;
    document.getElementById("tutorial-prev").disabled = stepIndex === 0;
    document.getElementById("tutorial-next").textContent = stepIndex === TUTORIAL_STEPS.length - 1 ? "Done" : "Next";
  }

  document.getElementById("btn-tutorial").addEventListener("click", () => {
    stepIndex = 0;
    render();
    dialog.showModal();
  });
  document.getElementById("tutorial-close").addEventListener("click", () => dialog.close());
  document.getElementById("tutorial-prev").addEventListener("click", () => {
    if (stepIndex > 0) { stepIndex -= 1; render(); }
  });
  document.getElementById("tutorial-next").addEventListener("click", () => {
    if (stepIndex < TUTORIAL_STEPS.length - 1) { stepIndex += 1; render(); }
    else dialog.close();
  });
  document.getElementById("tutorial-try").addEventListener("click", () => {
    TUTORIAL_STEPS[stepIndex].action(actions);
    dialog.close();
  });
}
