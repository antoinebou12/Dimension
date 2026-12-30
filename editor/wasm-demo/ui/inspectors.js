// Inspector panel builders for Dimension Studio (Object, Model & Tet, Physics, Render).

import { el, sliderControl, vec3Control } from "./dom.js";

export const SWATCHES = ["#5b8def", "#ef6b73", "#52c4a0", "#f5a65b", "#9f7aea", "#38bdf8", "#f472b6", "#64748b"];
export const BUILTIN_MODELS = [
  ["torus", "Torus"],
  ["l-bracket", "L-Bracket"],
  ["icosphere", "Icosphere"],
  ["cylinder", "Cylinder"],
  ["cube", "Cube"],
];
export const TEXTURE_KINDS = ["none", "noise", "checker", "wood", "brick", "grid"];
const CSG_SHAPES = ["box", "sphere", "cylinder", "torus"];

export function renderObjectInspector(pane, ctx) {
  pane.replaceChildren();
  const doc = ctx.getDoc();
  const selectedId = ctx.getSelectedId();
  const node = doc.nodes.find((n) => n.id === selectedId);
  if (!node) {
    pane.append(el("p", { class: "note-box", text: "Select any item in the Scene Tree or viewport to edit its exact position, texture, material, and metadata." }));
    return;
  }

  const nameInput = el("input", { id: "obj-name", type: "text", value: node.name });
  nameInput.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, name: nameInput.value.trim() || n.name })));
  const roleInput = el("input", { id: "obj-role", type: "text", value: node.role || "", placeholder: "e.g. ramp, specimen" });
  roleInput.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, role: roleInput.value.trim() })));

  const swatches = el("div", { class: "swatch-row" });
  for (const hex of SWATCHES) {
    swatches.append(el("button", {
      type: "button",
      class: `swatch${node.color.toLowerCase() === hex ? " active" : ""}`,
      style: `background:${hex}`,
      "aria-label": `Color ${hex}`,
      onclick: () => {
        ctx.patchNode(node.id, (n) => ({ ...n, color: hex }));
        renderObjectInspector(pane, ctx);
      },
    }));
  }
  const picker = el("input", { type: "color", class: "color-input", value: node.color, "aria-label": "Custom color" });
  picker.addEventListener("input", () => ctx.patchNode(node.id, (n) => ({ ...n, color: picker.value })));
  swatches.append(picker);

  const texSelect = el("select", { id: "obj-texture" }, ...TEXTURE_KINDS.map((t) => el("option", { value: t, text: t })));
  texSelect.value = node.texture || "noise";
  texSelect.addEventListener("change", () => {
    ctx.patchNode(node.id, (n) => ({ ...n, texture: texSelect.value }));
    ctx.applyProceduralTexture(texSelect.value);
  });

  pane.append(
    el("div", { class: "field-row" }, el("label", { for: "obj-name", text: "Name" }), nameInput),
    el("div", { class: "field-row" }, el("label", { for: "obj-role", text: "Role" }), roleInput),
    el("p", { class: "section-label", text: "Color & Procedural Texture" }),
    swatches,
    el("div", { class: "field-row" }, el("label", { for: "obj-texture", text: "Texture" }), texSelect),
    sliderControl({ label: "Bump scale", value: node.bump_scale ?? 0.35, min: 0, max: 1.5, step: 0.05, onInput: (bump_scale) => ctx.patchNode(node.id, (n) => ({ ...n, bump_scale })) }),
    vec3Control("Position (m)", node.position, 0.1, (position) => {
      ctx.patchNode(node.id, (n) => ({ ...n, position }));
      renderObjectInspector(pane, ctx);
    }),
    vec3Control("Rotation (deg)", node.rotation_deg, 5, (rotation_deg) => {
      ctx.patchNode(node.id, (n) => ({ ...n, rotation_deg }));
      renderObjectInspector(pane, ctx);
    }),
  );

  const k = node.kind;
  if (k?.type === "light") {
    const lKind = el("select", { id: "light-kind" }, ...["point", "directional", "spot"].map((opt) => el("option", { value: opt, text: opt })));
    lKind.value = k.kind || "point";
    lKind.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, kind: lKind.value } })));
    pane.append(
      el("p", { class: "section-label", text: "Light Settings" }),
      el("div", { class: "field-row" }, el("label", { for: "light-kind", text: "Light type" }), lKind),
      sliderControl({ label: "Intensity", value: k.intensity ?? 1.5, min: 0.1, max: 6.0, step: 0.1, onInput: (intensity) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, intensity } })) }),
      sliderControl({ label: "Range (m)", value: k.range ?? 16, min: 2, max: 40, step: 1, format: (v) => v.toFixed(0), onInput: (range) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, range } })) }),
    );
  } else if (k?.type === "camera") {
    pane.append(
      el("p", { class: "section-label", text: "Camera Settings" }),
      sliderControl({ label: "FOV (deg)", value: k.fov_deg ?? 45, min: 25, max: 90, step: 1, format: (v) => v.toFixed(0), onInput: (fov_deg) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, fov_deg } })) }),
      vec3Control("Look target", k.target || [0, 1, 0], 0.2, (target) => {
        ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, target } }));
        renderObjectInspector(pane, ctx);
      }),
      el("button", {
        type: "button",
        class: "btn btn-primary btn-full",
        text: "Look Through Camera",
        onclick: () => ctx.lookThroughCamera(node),
      }),
    );
  } else if (k?.type === "stickfigure") {
    pane.append(
      el("p", { class: "section-label", text: "Muscle Drivers" }),
      sliderControl({ label: "Arm muscle", value: k.muscle_arm ?? 0.5, min: -1, max: 1, step: 0.05, onInput: (muscle_arm) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, muscle_arm } })) }),
      sliderControl({ label: "Leg muscle", value: k.muscle_leg ?? 0.2, min: -1, max: 1, step: 0.05, onInput: (muscle_leg) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, muscle_leg } })) }),
      sliderControl({ label: "Joint stiffness", value: k.stiffness ?? 42, min: 8, max: 100, step: 2, format: (v) => v.toFixed(0), onInput: (stiffness) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, stiffness } })) }),
    );
  } else if (k?.type === "voxelcsg") {
    const opSel = el("select", { id: "csg-op" }, ...["union", "subtract", "intersect"].map((o) => el("option", { value: o, text: o })));
    opSel.value = k.op || "subtract";
    opSel.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, op: opSel.value } })));
    const aSel = el("select", { id: "csg-a" }, ...CSG_SHAPES.map((s) => el("option", { value: s, text: s })));
    aSel.value = k.shape_a || "box";
    aSel.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, shape_a: aSel.value } })));
    const bSel = el("select", { id: "csg-b" }, ...CSG_SHAPES.map((s) => el("option", { value: s, text: s })));
    bSel.value = k.shape_b || "sphere";
    bSel.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, shape_b: bSel.value } })));
    pane.append(
      el("p", { class: "section-label", text: "Voxel CSG Booleans" }),
      el("div", { class: "field-row" }, el("label", { for: "csg-op", text: "Operation" }), opSel),
      el("div", { class: "field-row" }, el("label", { for: "csg-a", text: "Shape A" }), aSel),
      el("div", { class: "field-row" }, el("label", { for: "csg-b", text: "Shape B" }), bSel),
      sliderControl({ label: "Smooth passes", value: k.smooth_passes ?? 0, min: 0, max: 4, step: 1, format: (v) => String(v), onInput: (smooth_passes) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, smooth_passes: Math.round(smooth_passes) } })) }),
      el("button", {
        type: "button",
        class: "btn btn-primary btn-full",
        text: "Convert to Soft Tet",
        onclick: () => ctx.convertVoxelToSoft(node.id),
      }),
    );
  } else if (k?.type === "water") {
    pane.append(
      sliderControl({ label: "Spacing (m)", value: k.spacing, min: 0.1, max: 0.36, step: 0.02, onInput: (spacing) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, spacing } })) }),
      sliderControl({ label: "Density (kg/m^3)", value: k.density, min: 200, max: 3000, step: 50, format: (v) => v.toFixed(0), onInput: (density) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, density } })) }),
    );
  } else if (k?.type === "spring") {
    pane.append(
      sliderControl({ label: "Stiffness (N/m)", value: k.stiffness, min: 5, max: 200, step: 1, format: (v) => v.toFixed(0), onInput: (stiffness) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, stiffness } })) }),
      sliderControl({ label: "Damping", value: k.damping, min: 0, max: 12, step: 0.1, onInput: (damping) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, damping } })) }),
      sliderControl({ label: "Rest length (m)", value: k.rest_length, min: 0.4, max: 4.0, step: 0.1, onInput: (rest_length) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, rest_length } })) }),
    );
  } else if (k?.type === "thin") {
    pane.append(
      sliderControl({ label: "Stiffness (Pa)", value: k.young, min: 2000, max: 120000, step: 1000, format: (v) => v.toFixed(0), onInput: (young) => ctx.patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, young } })) }),
    );
  }

  if (node.role === "urdf-link" || node.name.startsWith("Robot:")) {
    pane.append(
      el("p", { class: "section-label", text: "URDF Path Control (Stiff PD)" }),
      el("div", { class: "btn-row" },
        el("button", { type: "button", class: "btn btn-accent", text: "Draw Path", onclick: () => ctx.setTool("path") }),
        el("button", { type: "button", class: "btn", text: "Preset Arc", onclick: () => ctx.loadPresetRobotArc() }),
      ),
      el("button", { type: "button", class: "btn btn-full", text: "Clear Path", onclick: () => ctx.clearRobotWaypoints() }),
    );
  }

  const dynCheck = el("input", { id: "obj-dynamic", type: "checkbox" });
  dynCheck.checked = Boolean(node.physics.dynamic);
  dynCheck.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, dynamic: dynCheck.checked } })));
  const asymCheck = el("input", { id: "obj-asym", type: "checkbox" });
  asymCheck.checked = Boolean(node.physics.asymmetric_friction);
  asymCheck.addEventListener("change", () => {
    ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, asymmetric_friction: asymCheck.checked } }));
    renderObjectInspector(pane, ctx);
  });
  const noteArea = el("textarea", { rows: 2, placeholder: "Descriptive note for humans and AI..." });
  noteArea.value = node.comment || "";
  noteArea.addEventListener("change", () => ctx.patchNode(node.id, (n) => ({ ...n, comment: noteArea.value })));

  pane.append(
    el("p", { class: "section-label", text: "Physics Material" }),
    el("label", { class: "check-row" }, el("span", { text: "Dynamic body" }), dynCheck),
    sliderControl({ label: "Mass (kg)", value: node.physics.mass, min: 0.1, max: 20, step: 0.1, onInput: (mass) => ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mass } })) }),
    sliderControl({ label: "Friction (μ)", value: node.physics.friction, min: 0, max: 1.5, step: 0.02, onInput: (friction) => ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, friction } })) }),
    sliderControl({ label: "Restitution", value: node.physics.restitution, min: 0, max: 1.0, step: 0.02, onInput: (restitution) => ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, restitution } })) }),
    el("label", { class: "check-row" }, el("span", { text: "Asymmetric friction" }), asymCheck),
  );
  if (node.physics.asymmetric_friction) {
    pane.append(
      sliderControl({ label: "mu forward (+X)", value: node.physics.mu_forward ?? 0.15, min: 0, max: 1.5, step: 0.02, onInput: (mu_forward) => ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mu_forward } })) }),
      sliderControl({ label: "mu backward (-X)", value: node.physics.mu_backward ?? 0.85, min: 0, max: 1.5, step: 0.02, onInput: (mu_backward) => ctx.patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mu_backward } })) }),
    );
  }

  pane.append(
    el("p", { class: "section-label", text: "Note / Description" }),
    noteArea,
    el("div", { class: "btn-row" },
      el("button", { type: "button", class: "btn", text: "Duplicate", onclick: () => ctx.duplicateNode(node.id) }),
      el("button", { type: "button", class: "btn btn-danger", text: "Delete", onclick: () => ctx.deleteNode(node.id) }),
    ),
  );
}

export function renderModelInspector(pane, ctx) {
  pane.replaceChildren();
  const doc = ctx.getDoc();
  const selectedId = ctx.getSelectedId();
  const modelState = ctx.getModelState();

  const addGrid = el("div", { class: "model-grid" });
  for (const [id, label] of BUILTIN_MODELS) {
    addGrid.append(el("button", {
      type: "button",
      class: "btn",
      text: `+ ${label}`,
      onclick: () => ctx.addBuiltinModel(id, label),
    }));
  }
  pane.append(
    el("p", { class: "section-label", text: "Add Built-In Watertight Model" }),
    addGrid,
    el("div", { class: "btn-row" },
      el("button", { type: "button", class: "btn btn-accent", text: "Load STL / OBJ", onclick: () => ctx.openImportDialog("stl") }),
      el("button", { type: "button", class: "btn", text: "Sample STL", onclick: () => ctx.loadSampleStl() }),
    ),
  );

  const node = doc.nodes.find((n) => n.id === selectedId);
  if (!node || node.kind?.type !== "mesh") {
    pane.append(el("p", { class: "note-box", text: "Select a mesh node (or add Torus, L-Bracket, or an STL file above) to inspect diagnostics, smooth, scale, and tetrahedralize it." }));
    return;
  }

  const stats = ctx.getMeshStats(node.id);
  if (stats) {
    pane.append(
      el("p", { class: "section-label", text: `Mesh Diagnostics: ${node.name}` }),
      el("div", { class: "stats-grid" },
        el("div", { class: "stat-card" }, el("span", { text: "Surface" }), el("strong", { text: `${stats.vertex_count} v / ${stats.triangle_count} tri` })),
        el("div", { class: "stat-card" }, el("span", { text: "Tetrahedra" }), el("strong", { text: stats.tet_count ? `${stats.tet_count} tets` : "none" })),
        el("div", { class: "stat-card" }, el("span", { text: "Watertight" }), el("strong", { text: stats.watertight ? "Yes" : "Open edges" })),
        el("div", { class: "stat-card" }, el("span", { text: "Volume" }), el("strong", { text: `${stats.volume.toFixed(3)} m^3` })),
        el("div", { class: "stat-card" }, el("span", { text: "Mean quality" }), el("strong", { text: stats.tet_count ? stats.mean_tet_quality.toFixed(2) : "n/a" })),
        el("div", { class: "stat-card" }, el("span", { text: "Min dihedral" }), el("strong", { text: stats.tet_count ? `${stats.min_dihedral_deg.toFixed(1)} deg` : "n/a" })),
      ),
    );
  }

  const softCheck = el("input", { id: "tet-simulate-soft", type: "checkbox" });
  softCheck.checked = Boolean(node.kind.simulate_soft);
  const showTetCheck = el("input", { id: "tet-wire-toggle", type: "checkbox" });
  showTetCheck.checked = Boolean(doc.render.show_tets);
  showTetCheck.addEventListener("change", () => ctx.saveRender({ show_tets: showTetCheck.checked }));

  pane.append(
    el("p", { class: "section-label", text: "Model Editor" }),
    sliderControl({ label: "Scale factor", value: modelState.scaleFactor, min: 0.5, max: 2.0, step: 0.05, onInput: (v) => { modelState.scaleFactor = v; } }),
    el("div", { class: "btn-row" },
      el("button", { type: "button", class: "btn", text: "Scale & Center", onclick: () => ctx.scaleNodeMesh(node.id, modelState.scaleFactor) }),
      el("button", { type: "button", class: "btn", text: "Smooth Mesh", onclick: () => ctx.smoothNode(node.id, modelState.smoothIters) }),
    ),
    sliderControl({ label: "Smooth iterations", value: modelState.smoothIters, min: 1, max: 8, step: 1, format: (v) => String(v), onInput: (v) => { modelState.smoothIters = Math.round(v); } }),
    el("p", { class: "section-label", text: "Tetrahedralizer (geometry::TetMesh)" }),
    sliderControl({ label: "Tet grid resolution", value: modelState.tetResolution, min: 3, max: 12, step: 1, format: (v) => `${v} x ${v} x ${v}`, onInput: (v) => { modelState.tetResolution = Math.round(v); } }),
    el("label", { class: "check-row" }, el("span", { text: "Simulate as Soft Body (FEM)" }), softCheck),
    el("label", { class: "check-row" }, el("span", { text: "Show Tet Wireframe" }), showTetCheck),
    el("button", {
      type: "button",
      class: "btn btn-primary btn-full",
      id: "btn-tetrahedralize",
      text: "Tetrahedralize Mesh",
      onclick: () => ctx.tetrahedralizeNode(node.id, modelState.tetResolution, softCheck.checked),
    }),
  );
}

export function renderPhysicsInspector(pane, ctx) {
  pane.replaceChildren();
  const doc = ctx.getDoc();
  const sim = doc.sim;
  const saveSim = (patch) => ctx.saveSim(patch);

  const solverSelect = el("select", { id: "sim-solver" },
    el("option", { value: "soft-step", text: "soft-step (balanced)" }),
    el("option", { value: "pbd", text: "pbd (position-based)" }),
    el("option", { value: "xpbd", text: "xpbd (stiff joints)" }),
    el("option", { value: "avbd", text: "avbd (stacks)" }),
    el("option", { value: "cg", text: "cg (conjugate gradient)" }),
    el("option", { value: "cr", text: "cr (conjugate residual)" }),
  );
  solverSelect.value = sim.solver;
  solverSelect.addEventListener("change", () => saveSim({ solver: solverSelect.value }));

  const softSelect = el("select", { id: "sim-soft-solver" },
    el("option", { value: "vbd", text: "vbd (vertex block descent)" }),
    el("option", { value: "xpbd", text: "xpbd (tet constraints)" }),
    el("option", { value: "neural", text: "neural optimizer" }),
  );
  softSelect.value = sim.soft_solver;
  softSelect.addEventListener("change", () => saveSim({ soft_solver: softSelect.value }));

  const sleepCheck = el("input", { type: "checkbox" });
  sleepCheck.checked = Boolean(sim.sleeping);
  sleepCheck.addEventListener("change", () => saveSim({ sleeping: sleepCheck.checked }));

  const selfColCheck = el("input", { id: "sim-self-collision", type: "checkbox" });
  selfColCheck.checked = Boolean(sim.self_collision);
  selfColCheck.addEventListener("change", () => saveSim({ self_collision: selfColCheck.checked }));

  const asymGlobal = el("input", { id: "sim-asym", type: "checkbox" });
  asymGlobal.checked = Boolean(sim.asymmetric_friction);
  asymGlobal.addEventListener("change", () => {
    saveSim({ asymmetric_friction: asymGlobal.checked });
    renderPhysicsInspector(pane, ctx);
  });

  pane.append(
    el("div", { class: "note-box", text: doc.mode === "2d" ? "Active scene solver: true 2D XY plane (z locked, Drag 2D enabled)." : "Active scene solver: full 3D rigid/soft/fluid pipeline." }),
    el("div", { class: "field-row" }, el("label", { for: "sim-solver", text: "Rigid solver" }), solverSelect),
    el("div", { class: "field-row" }, el("label", { for: "sim-soft-solver", text: "Soft solver" }), softSelect),
    vec3Control("Gravity (m/s^2)", sim.gravity, 0.5, (gravity) => saveSim({ gravity })),
    sliderControl({ label: "Substeps", value: sim.substeps, min: 1, max: 16, step: 1, format: (v) => String(v), onInput: (substeps) => saveSim({ substeps: Math.round(substeps) }) }),
    sliderControl({ label: "Iterations", value: sim.iterations, min: 1, max: 16, step: 1, format: (v) => String(v), onInput: (iterations) => saveSim({ iterations: Math.round(iterations) }) }),
    sliderControl({ label: "Global friction", value: sim.global_friction, min: 0, max: 1.5, step: 0.02, onInput: (global_friction) => saveSim({ global_friction }) }),
    sliderControl({ label: "Rolling friction", value: sim.rolling_friction, min: 0, max: 0.5, step: 0.01, onInput: (rolling_friction) => saveSim({ rolling_friction }) }),
    sliderControl({ label: "Damping", value: sim.damping, min: 0, max: 0.5, step: 0.01, onInput: (damping) => saveSim({ damping }) }),
    el("label", { class: "check-row" }, el("span", { text: "Soft self-collisions" }), selfColCheck),
    el("label", { class: "check-row" }, el("span", { text: "Allow sleeping" }), sleepCheck),
    el("label", { class: "check-row" }, el("span", { text: "Global asymmetric friction" }), asymGlobal),
  );
  if (sim.asymmetric_friction) {
    pane.append(
      sliderControl({ label: "mu forward (+X)", value: sim.mu_forward ?? 0.15, min: 0, max: 1.5, step: 0.02, onInput: (mu_forward) => saveSim({ mu_forward }) }),
      sliderControl({ label: "mu backward (-X)", value: sim.mu_backward ?? 0.85, min: 0, max: 1.5, step: 0.02, onInput: (mu_backward) => saveSim({ mu_backward }) }),
    );
  }
}

export function renderRenderInspector(pane, ctx) {
  pane.replaceChildren();
  const doc = ctx.getDoc();
  const r = doc.render;

  const backendSel = el("select", { id: "render-backend" },
    el("option", { value: "auto", text: "Auto (WebGPU -> WebGL2)" }),
    el("option", { value: "webgpu", text: "WebGPU" }),
    el("option", { value: "webgl2", text: "WebGL2" }),
  );
  backendSel.value = r.backend || "auto";
  backendSel.addEventListener("change", () => ctx.setBackend(backendSel.value));

  const algoSelect = el("select", { id: "render-algo" },
    el("option", { value: "shaded", text: "Shaded (Bump + Lights)" }),
    el("option", { value: "flat", text: "Flat facets" }),
    el("option", { value: "wireframe", text: "Wireframe" }),
    el("option", { value: "normals", text: "Surface normals" }),
    el("option", { value: "contacts", text: "Sleep / velocity debug" }),
    el("option", { value: "tet-wireframe", text: "Tet wireframe x-ray" }),
  );
  algoSelect.value = r.algorithm;
  algoSelect.addEventListener("change", () => ctx.saveRender({ algorithm: algoSelect.value }));

  const toggleRow = (label, key, id) => {
    const box = el("input", { type: "checkbox", id });
    box.checked = Boolean(r[key]);
    box.addEventListener("change", () => ctx.saveRender({ [key]: box.checked }));
    return el("label", { class: "check-row" }, el("span", { text: label }), box);
  };

  const preview = el("textarea", { class: "api-box", rows: 5, readonly: true });
  preview.value = ctx.exportPrettyJson();

  pane.append(
    el("div", { class: "field-row" }, el("label", { for: "render-backend", text: "Backend" }), backendSel),
    el("div", { class: "field-row" }, el("label", { for: "render-algo", text: "Algorithm" }), algoSelect),
    sliderControl({ label: "Bump intensity", value: r.bump_strength ?? 0.45, min: 0, max: 1.5, step: 0.05, onInput: (bump_strength) => ctx.saveRender({ bump_strength }) }),
    sliderControl({ label: "Mist density", value: r.mist_density ?? 0.045, min: 0, max: 0.25, step: 0.01, onInput: (mist_density) => ctx.saveRender({ mist_density }) }),
    sliderControl({ label: "Ambient light", value: r.ambient, min: 0.05, max: 0.85, step: 0.02, onInput: (ambient) => ctx.saveRender({ ambient }) }),
    sliderControl({ label: "Light azimuth", value: r.light_azimuth_deg, min: -180, max: 180, step: 2, format: (v) => `${v.toFixed(0)} deg`, onInput: (light_azimuth_deg) => ctx.saveRender({ light_azimuth_deg }) }),
    sliderControl({ label: "Light elevation", value: r.light_elevation_deg, min: 10, max: 85, step: 1, format: (v) => `${v.toFixed(0)} deg`, onInput: (light_elevation_deg) => ctx.saveRender({ light_elevation_deg }) }),
    toggleRow("Show contact clusters", "show_contact_clusters", "chk-clusters"),
    toggleRow("Show simulation islands", "show_islands", "chk-islands"),
    toggleRow("Show lights", "show_lights", "chk-lights"),
    toggleRow("Show cameras", "show_cameras", "chk-cameras"),
    toggleRow("Show grid", "show_grid", "chk-grid"),
    toggleRow("Show XYZ axes", "show_axes", "chk-axes"),
    toggleRow("Show velocity vectors", "show_velocities", "chk-vel"),
    toggleRow("Show tet wireframe", "show_tets", "chk-tets"),
    el("button", { type: "button", class: "btn btn-mist btn-full", text: "Offline Render (Mist)", onclick: () => ctx.openOfflineRender() }),
    el("p", { class: "section-label", text: "Reusable File & Software / AI API" }),
    el("div", { class: "btn-row" },
      el("button", { type: "button", class: "btn btn-primary", text: "Download JSON", onclick: () => ctx.exportSceneFile() }),
      el("button", { type: "button", class: "btn", text: "Copy Schema", onclick: () => ctx.copySchema() }),
    ),
    preview,
  );
}
