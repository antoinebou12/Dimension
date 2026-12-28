// Dimension Studio standalone SPA:
// - Genuine collapsible nested Scene Tree with category folders & parent-child branching
// - Hardware depth-tested WebGL2 viewport + transparent 2D overlay (zero z-fighting)
// - Built-in watertight Model Loader + STL/OBJ/URDF/USDA/JSON importer + Drag-and-Drop
// - In-app Mesh Editor & Tetrahedralizer backed by geometry::TetMesh / smooth_uniform
// - Exportable .dimension.json files & self-describing window.DimensionStudio API for future AI
// - Interactive 6-step Tutorial dialog

import init, { Editor } from "./pkg/editor.js";
import { Viewport3D } from "./viewport3d.js";

const SWATCHES = ["#5b8def", "#ef6b73", "#52c4a0", "#f5a65b", "#9f7aea", "#38bdf8", "#f472b6", "#64748b"];
const BUILTIN_MODELS = [
  ["torus", "Torus"],
  ["l-bracket", "L-Bracket"],
  ["icosphere", "Icosphere"],
  ["cylinder", "Cylinder"],
  ["cube", "Cube"],
];

const PRESET_CAMERAS = {
  "friction-ramp": { yaw: 0.54, pitch: 0.36, distance: 8.6, target: [0.0, 1.1, 0.0] },
  "soft-tet-drop": { yaw: 0.45, pitch: 0.28, distance: 5.4, target: [0.1, 1.25, 0.0] },
  "water-and-thin": { yaw: 0.42, pitch: 0.3, distance: 6.4, target: [0.1, 1.2, 0.0] },
  "springs-and-rods": { cx: 0.3, cy: 1.9, zoom: 86 },
  "box-stack": { yaw: 0.35, pitch: 0.28, distance: 8.6, target: [-0.4, 1.5, 0.0] },
  "robot-arm": { yaw: 0.65, pitch: 0.32, distance: 3.8, target: [0.2, 0.65, 0.0] },
  "usd-stage": { yaw: 0.55, pitch: 0.36, distance: 4.8, target: [0.0, 0.75, 0.0] },
  sandbox: { yaw: 0.52, pitch: 0.36, distance: 5.5, target: [0.0, 0.85, 0.0] },
};

const TUTORIAL_STEPS = [
  {
    title: "1. Real Hierarchical Scene Tree",
    body: "The left panel organizes every object in your scene as a real collapsible tree with branch connectors.",
    bullets: [
      "Top-level folders group Environment, Rigid Bodies, Models & Soft Tets, Fluids/Springs/Rods, and Joints.",
      "URDF robots and USD assemblies nest child links right under their parent link.",
      "Click the eye icon to hide/disable any branch, or use + Box / + Water / + Model to add items.",
    ],
    actionLabel: "Load URDF tree",
    action: (ctx) => ctx.loadPreset("robot-arm"),
  },
  {
    title: "2. Zero-Z-Fighting WebGL2 Viewport & Cut Tool",
    body: "The center viewport uses a 24-bit hardware WebGL2 depth buffer with polygon offset so grids, solids, and tetrahedral wireframes never flicker or z-fight.",
    bullets: [
      "Drag to orbit (3D), Shift+drag to pan, scroll to zoom, and click any body to select it.",
      "Switch to Cut and drag a line across any soft sheet, tet mesh, spring, or rod chain to slice it live.",
      "Drag-and-drop .stl, .obj, .urdf, .usda, or .dimension.json files straight onto the viewport.",
    ],
    actionLabel: "Try Water & Cut",
    action: (ctx) => { ctx.loadPreset("water-and-thin"); ctx.setTool("cut"); },
  },
  {
    title: "3. Exact Numeric Positions & Materials",
    body: "Select any item in the Scene Tree or viewport to inspect and edit its exact coordinates, rotation, color, mass, friction, and semantic role.",
    bullets: [
      "Position (X, Y, Z) in meters and Rotation (X, Y, Z) in degrees update the live physics world immediately.",
      "Role, tags, and comment fields keep scenes descriptive for both teammates and future AI agents.",
    ],
    actionLabel: "Open Object tab",
    action: (ctx) => ctx.switchTab("object"),
  },
  {
    title: "4. Model Loader & In-App Tetrahedralizer",
    body: "Load binary or ASCII STL files, Wavefront OBJ meshes, or built-in watertight CAD shapes, edit them, and tetrahedralize their interior inside Studio.",
    bullets: [
      "Smooth Mesh runs uniform Laplacian smoothing via geometry::smooth_uniform.",
      "Tetrahedralize uses geometry::TetMesh::tetrahedralize_surface with automatic vertex welding and winding repair.",
      "Enable Simulate as Soft Body (FEM) to turn any closed STL into a deformable Neo-Hookean object.",
    ],
    actionLabel: "Load Soft Tet Drop",
    action: (ctx) => { ctx.loadPreset("soft-tet-drop"); ctx.switchTab("model"); },
  },
  {
    title: "5. Physics Solvers & Play / Pause",
    body: "Switch rigid and soft solvers live while exploring preconfigured scenes with Play, Pause, Step, and Reset.",
    bullets: [
      "Rigid solvers: soft-step (balanced), xpbd (stiff joints), and avbd (tall stacks).",
      "Soft solvers: vbd (vertex block descent), xpbd, and neural.",
      "Use Render tab to toggle Shaded, Flat, Wireframe, Normals, Contacts, or Tet Wireframe modes.",
    ],
    actionLabel: "Open Physics tab",
    action: (ctx) => ctx.switchTab("physics"),
  },
  {
    title: "6. Reusable Scene Files & Future AI Schema",
    body: "Every scene exports to a self-describing .dimension.json file containing units, semantic roles, solver config, and geometry.",
    bullets: [
      "Click Export in the top bar to download a reusable .dimension.json file.",
      "Software and future AI agents can read window.DimensionStudio.getSchema() and call applyCommand(...).",
      "Share copies a static ?scene=... URL without needing any backend database.",
    ],
    actionLabel: "Open Render & API",
    action: (ctx) => ctx.switchTab("render"),
  },
];

function encodeShare(json) {
  const bytes = new TextEncoder().encode(json);
  let binary = "";
  for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function decodeShare(encoded) {
  const padded = encoded.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(encoded.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return new TextDecoder().decode(bytes);
}

function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === "class") node.className = v;
    else if (k === "text") node.textContent = v;
    else if (k.startsWith("on") && typeof v === "function") node.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) node.setAttribute(k, v === true ? "" : String(v));
  }
  node.append(...children);
  return node;
}

function sliderControl({ label, value, min, max, step, format = (v) => v.toFixed(2), onInput }) {
  const readout = el("strong", { text: format(value) });
  const input = el("input", { type: "range", min, max, step, value, "aria-label": label });
  input.addEventListener("input", () => {
    const v = Number.parseFloat(input.value);
    readout.textContent = format(v);
    onInput(v);
  });
  return el("div", { class: "slider-row" }, el("div", { class: "slider-head" }, el("span", { text: label }), readout), input);
}

function vec3Control(label, values, step, onChange) {
  const cells = ["X", "Y", "Z"].map((axis, i) => {
    const input = el("input", {
      type: "number",
      step,
      value: Number(values[i] ?? 0).toFixed(2),
      "aria-label": `${label} ${axis}`,
    });
    input.addEventListener("change", () => {
      const next = [...values];
      next[i] = Number.parseFloat(input.value) || 0;
      onChange(next);
    });
    return el("label", { class: "vec3-cell" }, axis, input);
  });
  return el("div", {}, el("p", { class: "section-label", text: label }), el("div", { class: "vec3-row" }, ...cells));
}

function downloadText(filename, content, mime = "application/json") {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

async function main() {
  await init();
  const editor = new Editor("friction-ramp");
  let doc = JSON.parse(editor.exportJson());
  let selectedId = doc.nodes.find((n) => n.kind?.type !== "ground")?.id ?? doc.nodes[0]?.id ?? null;
  let playing = true;
  let toastTimer = 0;
  let tetResolution = 5;
  let smoothIters = 2;
  let modelScaleFactor = 1.15;
  let tutorialStep = 0;
  const collapsedFolders = new Set();

  const canvas = document.getElementById("viewport-canvas");
  const overlay = document.getElementById("viewport-overlay");
  const dropzone = document.getElementById("viewport-dropzone");
  const treeList = document.getElementById("scene-tree");
  const treeCount = document.getElementById("tree-count");
  const paneObject = document.getElementById("pane-object");
  const paneModel = document.getElementById("pane-model");
  const panePhysics = document.getElementById("pane-physics");
  const paneRender = document.getElementById("pane-render");
  const presetSelect = document.getElementById("preset-select");
  const playBtn = document.getElementById("btn-play");
  const mode3dBtn = document.getElementById("mode-3d");
  const mode2dBtn = document.getElementById("mode-2d");
  const commentText = document.getElementById("editor-comment-text");
  const toastEl = document.getElementById("toast");

  function setTip(text) {
    commentText.textContent = text;
  }

  function showToast(msg) {
    toastEl.textContent = msg;
    toastEl.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastEl.hidden = true; }, 2600);
  }

  const viewport = new Viewport3D(canvas, overlay, {
    onSelect: (id) => {
      selectedId = id;
      const node = doc.nodes.find((n) => n.id === id);
      if (node?.comment) setTip(`${node.name}: ${node.comment}`);
      renderTree();
      renderObjectInspector();
      renderModelInspector();
    },
    onCut: (origin, normal) => {
      const report = JSON.parse(editor.cutPlane(origin[0], origin[1], origin[2], normal[0], normal[1], normal[2]));
      showToast(report.message);
      setTip(report.message);
      updateHud();
    },
  });
  document.getElementById("hud-backend").textContent = viewport.backendName;

  function syncDoc() {
    doc = JSON.parse(editor.exportJson());
    viewport.mode = doc.mode || "3d";
    if (!doc.nodes.some((n) => n.id === selectedId)) {
      selectedId = doc.nodes.find((n) => n.kind?.type !== "ground")?.id ?? doc.nodes[0]?.id ?? null;
    }
    const is2d = viewport.mode === "2d";
    mode2dBtn.classList.toggle("active", is2d);
    mode2dBtn.setAttribute("aria-pressed", String(is2d));
    mode3dBtn.classList.toggle("active", !is2d);
    mode3dBtn.setAttribute("aria-pressed", String(!is2d));
    document.getElementById("hud-mode").textContent = is2d ? "2D" : "3D";
  }

  function switchTab(name) {
    for (const tab of ["object", "model", "physics", "render"]) {
      const btn = document.getElementById(`tab-${tab}`);
      const pane = document.getElementById(`pane-${tab}`);
      const active = tab === name;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", String(active));
      pane.hidden = !active;
    }
  }

  function setTool(name) {
    viewport.tool = name;
    canvas.classList.toggle("tool-cut", name === "cut");
    for (const btn of document.querySelectorAll("[data-tool]")) {
      const active = btn.dataset.tool === name;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
    setTip(
      name === "cut"
        ? "Cut mode: drag a line across any soft sheet, tetrahedralized body, spring coil, or rod chain."
        : "Drag to orbit (3D) or pan (2D). Drop .stl, .obj, .urdf, .usda, or .json files right onto the viewport.",
    );
  }

  function applyPresetCamera(preset) {
    const cam = PRESET_CAMERAS[preset];
    if (!cam) return;
    if (cam.zoom) viewport.ortho = { cx: cam.cx, cy: cam.cy, zoom: cam.zoom };
    else viewport.camera = { yaw: cam.yaw, pitch: cam.pitch, distance: cam.distance, target: [...cam.target] };
  }

  function loadPreset(preset) {
    editor.loadPreset(preset);
    presetSelect.value = preset;
    viewport.meshCache.clear();
    applyPresetCamera(preset);
    syncDoc();
    renderAll();
    setTip(doc.description || `Loaded preset: ${doc.name}`);
  }

  function setPlaying(value) {
    playing = Boolean(value);
    playBtn.textContent = playing ? "Pause" : "Play";
    playBtn.setAttribute("aria-pressed", String(playing));
  }

  function updateHud() {
    const stats = JSON.parse(editor.statsJson());
    document.getElementById("hud-solver").textContent = stats.solver;
    document.getElementById("hud-time").textContent = `${stats.time.toFixed(2)} s`;
    document.getElementById("hud-bodies").textContent = String(stats.body_count);
    document.getElementById("hud-tets").textContent = String(stats.tet_count);
    document.getElementById("hud-particles").textContent = String(stats.particle_count);
  }

  function updateNode(node) {
    editor.updateNode(node.id, JSON.stringify(node));
    viewport.invalidateMesh(node.id);
    syncDoc();
    renderTree();
  }

  function patchNode(id, fn) {
    const current = doc.nodes.find((item) => item.id === id);
    if (!current) return;
    updateNode(fn(current));
  }

  function categoryForNode(node) {
    const t = node.kind?.type;
    if (t === "ground" || node.role === "ramp" || node.role === "environment") return "Environment";
    if (t === "mesh" || t === "thin") return "Models & Soft Tets";
    if (t === "water" || t === "spring" || t === "rod") return "Fluids, Springs & Rods";
    return "Rigid Bodies";
  }

  function buildNodeItem(node, childrenByParent) {
    const children = childrenByParent.get(node.id) || [];
    const key = `node-${node.id}`;
    const hasKids = children.length > 0;
    const isCollapsed = collapsedFolders.has(key);
    const kindType = node.kind?.type || "item";
    const tetCount = kindType === "mesh" ? (node.kind.tets?.length || 0) : 0;
    const shortKind = { ground: "gnd", group: "grp", box: "box", sphere: "sph", capsule: "cap", cylinder: "cyl", mesh: "mesh", water: "h2o", spring: "spr", rod: "rod", thin: "thin" };
    const badge = tetCount > 0 ? `${tetCount}t` : (shortKind[kindType] || kindType);

    const toggle = hasKids
      ? el("button", {
          type: "button",
          class: "tree-toggle",
          "aria-label": isCollapsed ? `Expand ${node.name}` : `Collapse ${node.name}`,
          text: isCollapsed ? "▸" : "▾",
          onclick: (e) => {
            e.stopPropagation();
            if (isCollapsed) collapsedFolders.delete(key);
            else collapsedFolders.add(key);
            renderTree();
          },
        })
      : el("span", { class: "tree-toggle spacer", text: "" });

    const row = el(
      "div",
      {
        class: `tree-row${node.id === selectedId ? " selected" : ""}`,
        onclick: () => {
          selectedId = node.id;
          if (node.comment) setTip(`${node.name}: ${node.comment}`);
          renderTree();
          renderObjectInspector();
          renderModelInspector();
        },
      },
      toggle,
      el("span", { class: "tree-swatch", style: `background:${node.color}` }),
      el("span", { class: "tree-label", text: node.name }),
      el("span", {
        class: `tree-meta${(node.kind?.simulate_soft || kindType === "thin") ? " soft" : ""}`,
        text: badge,
      }),
      el("button", {
        type: "button",
        class: `tree-eye${node.visible ? "" : " off"}`,
        "aria-label": node.visible ? `Hide ${node.name}` : `Show ${node.name}`,
        text: node.visible ? "●" : "○",
        onclick: (e) => {
          e.stopPropagation();
          updateNode({ ...node, visible: !node.visible });
        },
      }),
    );

    const li = el(
      "li",
      {
        class: "tree-item",
        role: "treeitem",
        "aria-selected": String(node.id === selectedId),
        "aria-expanded": hasKids ? String(!isCollapsed) : null,
      },
      row,
    );
    if (hasKids && !isCollapsed) {
      const ul = el("ul", { class: "tree-children", role: "group" });
      for (const child of children) ul.append(buildNodeItem(child, childrenByParent));
      li.append(ul);
    }
    return li;
  }

  function buildFolder(key, label, glyph, glyphColor, childElements) {
    const isCollapsed = collapsedFolders.has(key);
    const toggle = el("button", {
      type: "button",
      class: "tree-toggle",
      "aria-label": isCollapsed ? `Expand ${label}` : `Collapse ${label}`,
      text: isCollapsed ? "▸" : "▾",
      onclick: (e) => {
        e.stopPropagation();
        if (isCollapsed) collapsedFolders.delete(key);
        else collapsedFolders.add(key);
        renderTree();
      },
    });
    const row = el(
      "div",
      {
        class: "tree-row folder",
        onclick: () => {
          if (isCollapsed) collapsedFolders.delete(key);
          else collapsedFolders.add(key);
          renderTree();
        },
      },
      toggle,
      el("span", { class: "tree-glyph", style: `background:${glyphColor}`, text: glyph }),
      el("span", { class: "tree-label", text: label }),
      el("span", { class: "tree-meta", text: String(childElements.length) }),
    );
    const li = el("li", { class: "tree-item", role: "treeitem", "aria-expanded": String(!isCollapsed) }, row);
    if (!isCollapsed && childElements.length) {
      li.append(el("ul", { class: "tree-children", role: "group" }, ...childElements));
    }
    return li;
  }

  function renderTree() {
    treeCount.textContent = String(doc.nodes.length);
    treeList.innerHTML = "";
    const byId = new Map(doc.nodes.map((n) => [n.id, n]));
    const childrenByParent = new Map();
    const roots = [];
    for (const node of doc.nodes) {
      if (node.parent != null && byId.has(node.parent)) {
        const list = childrenByParent.get(node.parent) || [];
        list.push(node);
        childrenByParent.set(node.parent, list);
      } else {
        roots.push(node);
      }
    }

    const buckets = new Map([
      ["Environment", []],
      ["Rigid Bodies", []],
      ["Models & Soft Tets", []],
      ["Fluids, Springs & Rods", []],
    ]);
    for (const node of roots) {
      const cat = categoryForNode(node);
      buckets.get(cat).push(buildNodeItem(node, childrenByParent));
    }

    const folderColors = {
      Environment: "#64748b",
      "Rigid Bodies": "#3b82f6",
      "Models & Soft Tets": "#ec4899",
      "Fluids, Springs & Rods": "#0ea5e9",
    };
    const folderGlyphs = {
      Environment: "E",
      "Rigid Bodies": "R",
      "Models & Soft Tets": "M",
      "Fluids, Springs & Rods": "F",
    };
    const topFolders = [];
    for (const [cat, items] of buckets.entries()) {
      if (items.length) topFolders.push(buildFolder(`cat-${cat}`, cat, folderGlyphs[cat], folderColors[cat], items));
    }
    if (doc.joints?.length) {
      const jointItems = doc.joints.map((j) =>
        el("li", { class: "tree-item", role: "treeitem" },
          el("div", { class: "tree-row" },
            el("span", { class: "tree-toggle spacer" }),
            el("span", { class: "tree-glyph", style: "background:#f59e0b", text: "J" }),
            el("span", { class: "tree-label", text: j.name }),
            el("span", { class: "tree-meta", text: j.kind }),
          ),
        ),
      );
      topFolders.push(buildFolder("cat-Joints", "Joints", "J", "#f59e0b", jointItems));
    }

    const rootItem = buildFolder("root-scene", doc.name || "Scene", "S", "#6366f1", topFolders);
    treeList.append(rootItem);
  }

  function renderObjectInspector() {
    paneObject.innerHTML = "";
    const node = doc.nodes.find((n) => n.id === selectedId);
    if (!node) {
      paneObject.append(el("p", { class: "note-box", text: "Select any item in the Scene Tree or viewport to edit its exact position, material, and metadata." }));
      return;
    }

    const nameInput = el("input", { id: "obj-name", type: "text", value: node.name });
    nameInput.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, name: nameInput.value.trim() || n.name })));
    const roleInput = el("input", { id: "obj-role", type: "text", value: node.role || "", placeholder: "e.g. ramp, specimen" });
    roleInput.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, role: roleInput.value.trim() })));

    const swatches = el("div", { class: "swatch-row" });
    for (const hex of SWATCHES) {
      swatches.append(el("button", {
        type: "button",
        class: `swatch${node.color.toLowerCase() === hex ? " active" : ""}`,
        style: `background:${hex}`,
        "aria-label": `Color ${hex}`,
        onclick: () => {
          patchNode(node.id, (n) => ({ ...n, color: hex }));
          renderObjectInspector();
        },
      }));
    }
    const picker = el("input", { type: "color", class: "color-input", value: node.color, "aria-label": "Custom color" });
    picker.addEventListener("input", () => patchNode(node.id, (n) => ({ ...n, color: picker.value })));
    swatches.append(picker);

    paneObject.append(
      el("div", { class: "field-row" }, el("label", { for: "obj-name", text: "Name" }), nameInput),
      el("div", { class: "field-row" }, el("label", { for: "obj-role", text: "Role" }), roleInput),
      el("p", { class: "section-label", text: "Color" }),
      swatches,
      vec3Control("Position (m)", node.position, 0.1, (position) => {
        patchNode(node.id, (n) => ({ ...n, position }));
        renderObjectInspector();
      }),
      vec3Control("Rotation (deg)", node.rotation_deg, 5, (rotation_deg) => {
        patchNode(node.id, (n) => ({ ...n, rotation_deg }));
        renderObjectInspector();
      }),
    );

    const k = node.kind;
    if (k?.type === "water") {
      paneObject.append(
        sliderControl({ label: "Spacing (m)", value: k.spacing, min: 0.1, max: 0.36, step: 0.02, onInput: (spacing) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, spacing } })) }),
        sliderControl({ label: "Density (kg/m^3)", value: k.density, min: 200, max: 3000, step: 50, format: (v) => v.toFixed(0), onInput: (density) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, density } })) }),
      );
    } else if (k?.type === "spring") {
      paneObject.append(
        sliderControl({ label: "Stiffness (N/m)", value: k.stiffness, min: 5, max: 200, step: 1, format: (v) => v.toFixed(0), onInput: (stiffness) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, stiffness } })) }),
        sliderControl({ label: "Damping", value: k.damping, min: 0, max: 12, step: 0.1, onInput: (damping) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, damping } })) }),
        sliderControl({ label: "Rest length (m)", value: k.rest_length, min: 0.4, max: 4.0, step: 0.1, onInput: (rest_length) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, rest_length } })) }),
      );
    } else if (k?.type === "thin") {
      paneObject.append(
        sliderControl({ label: "Stiffness (Pa)", value: k.young, min: 2000, max: 120000, step: 1000, format: (v) => v.toFixed(0), onInput: (young) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, young } })) }),
      );
    }

    const dynCheck = el("input", { id: "obj-dynamic", type: "checkbox" });
    dynCheck.checked = Boolean(node.physics.dynamic);
    dynCheck.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, dynamic: dynCheck.checked } })));
    const noteArea = el("textarea", { rows: 2, placeholder: "Descriptive note for humans and AI..." });
    noteArea.value = node.comment || "";
    noteArea.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, comment: noteArea.value })));

    paneObject.append(
      el("p", { class: "section-label", text: "Physics Material" }),
      el("label", { class: "check-row" }, el("span", { text: "Dynamic body" }), dynCheck),
      sliderControl({ label: "Mass (kg)", value: node.physics.mass, min: 0.1, max: 20, step: 0.1, onInput: (mass) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mass } })) }),
      sliderControl({ label: "Friction (μ)", value: node.physics.friction, min: 0, max: 1.5, step: 0.02, onInput: (friction) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, friction } })) }),
      sliderControl({ label: "Restitution", value: node.physics.restitution, min: 0, max: 1.0, step: 0.02, onInput: (restitution) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, restitution } })) }),
      el("p", { class: "section-label", text: "Note / Description" }),
      noteArea,
      el("div", { class: "btn-row" },
        el("button", {
          type: "button",
          class: "btn",
          text: "Duplicate",
          onclick: () => {
            const copy = editor.duplicateNode(node.id);
            if (copy) selectedId = copy;
            syncDoc();
            renderAll();
          },
        }),
        el("button", {
          type: "button",
          class: "btn btn-danger",
          text: "Delete",
          onclick: () => {
            editor.deleteNode(node.id);
            syncDoc();
            renderAll();
          },
        }),
      ),
    );
  }

  function renderModelInspector() {
    paneModel.innerHTML = "";
    const addGrid = el("div", { class: "model-grid" });
    for (const [id, label] of BUILTIN_MODELS) {
      addGrid.append(el("button", {
        type: "button",
        class: "btn",
        text: `+ ${label}`,
        onclick: () => {
          try {
            selectedId = editor.addBuiltinModel(id);
            viewport.meshCache.clear();
            syncDoc();
            renderAll();
            showToast(`Added ${label} mesh`);
          } catch (err) {
            showToast(String(err));
          }
        },
      }));
    }
    paneModel.append(
      el("p", { class: "section-label", text: "Add Built-In Watertight Model" }),
      addGrid,
      el("div", { class: "btn-row" },
        el("button", {
          type: "button",
          class: "btn btn-accent",
          text: "Load STL / OBJ",
          onclick: () => openImportDialog("stl"),
        }),
        el("button", {
          type: "button",
          class: "btn",
          text: "Sample STL",
          onclick: () => {
            const raw = Editor.sampleStl();
            const rep = JSON.parse(editor.importStl(new TextEncoder().encode(raw), "Sample Wedge STL"));
            selectedId = rep.root_id;
            viewport.meshCache.clear();
            syncDoc();
            renderAll();
            showToast("Loaded sample STL wedge");
          },
        }),
      ),
    );

    const node = doc.nodes.find((n) => n.id === selectedId);
    if (!node || node.kind?.type !== "mesh") {
      paneModel.append(el("p", {
        class: "note-box",
        text: "Select a mesh node (or add Torus, L-Bracket, or an STL file above) to inspect diagnostics, smooth, scale, and tetrahedralize it.",
      }));
      return;
    }

    const statsText = editor.nodeMeshStatsJson(node.id);
    const stats = statsText ? JSON.parse(statsText) : null;
    if (stats) {
      paneModel.append(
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
    showTetCheck.addEventListener("change", () => {
      editor.updateRender(JSON.stringify({ ...doc.render, show_tets: showTetCheck.checked }));
      syncDoc();
    });

    paneModel.append(
      el("p", { class: "section-label", text: "Model Editor" }),
      sliderControl({ label: "Scale factor", value: modelScaleFactor, min: 0.5, max: 2.0, step: 0.05, onInput: (v) => { modelScaleFactor = v; } }),
      el("div", { class: "btn-row" },
        el("button", {
          type: "button",
          class: "btn",
          text: "Scale & Center",
          onclick: () => {
            try {
              editor.scaleNodeMesh(node.id, modelScaleFactor, true);
              viewport.invalidateMesh(node.id);
              syncDoc();
              renderModelInspector();
              showToast(`Scaled by ${modelScaleFactor.toFixed(2)}x`);
            } catch (err) {
              showToast(String(err));
            }
          },
        }),
        el("button", {
          type: "button",
          class: "btn",
          text: "Smooth Mesh",
          onclick: () => {
            try {
              editor.smoothNode(node.id, smoothIters, 0.35);
              viewport.invalidateMesh(node.id);
              syncDoc();
              renderModelInspector();
              showToast(`Smoothed (${smoothIters} passes)`);
            } catch (err) {
              showToast(String(err));
            }
          },
        }),
      ),
      sliderControl({ label: "Smooth iterations", value: smoothIters, min: 1, max: 8, step: 1, format: (v) => String(v), onInput: (v) => { smoothIters = Math.round(v); } }),
      el("p", { class: "section-label", text: "Tetrahedralizer (geometry::TetMesh)" }),
      sliderControl({ label: "Tet grid resolution", value: tetResolution, min: 3, max: 12, step: 1, format: (v) => `${v} x ${v} x ${v}`, onInput: (v) => { tetResolution = Math.round(v); } }),
      el("label", { class: "check-row" }, el("span", { text: "Simulate as Soft Body (FEM)" }), softCheck),
      el("label", { class: "check-row" }, el("span", { text: "Show Tet Wireframe" }), showTetCheck),
      el("button", {
        type: "button",
        class: "btn btn-primary btn-full",
        id: "btn-tetrahedralize",
        text: "Tetrahedralize Mesh",
        onclick: () => {
          try {
            const res = JSON.parse(editor.tetrahedralizeNode(node.id, tetResolution, softCheck.checked));
            viewport.invalidateMesh(node.id);
            syncDoc();
            renderTree();
            renderModelInspector();
            updateHud();
            showToast(`Generated ${res.tet_count} tetrahedra (q=${res.mean_tet_quality.toFixed(2)})`);
          } catch (err) {
            showToast(String(err));
          }
        },
      }),
    );

    if (node.kind.simulate_soft) {
      paneModel.append(
        sliderControl({
          label: "Young's modulus (Pa)",
          value: node.kind.young ?? 28000,
          min: 2000,
          max: 150000,
          step: 1000,
          format: (v) => v.toFixed(0),
          onInput: (young) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, young } })),
        }),
        sliderControl({
          label: "Poisson ratio",
          value: node.kind.poisson ?? 0.32,
          min: 0.0,
          max: 0.45,
          step: 0.01,
          onInput: (poisson) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, poisson } })),
        }),
      );
    }
  }

  function renderPhysicsInspector() {
    panePhysics.innerHTML = "";
    const sim = doc.sim;
    const saveSim = (patch) => {
      editor.updateSim(JSON.stringify({ ...doc.sim, ...patch }));
      syncDoc();
      updateHud();
    };
    const solverSelect = el("select", { id: "sim-solver" },
      el("option", { value: "soft-step", text: "soft-step (balanced)" }),
      el("option", { value: "xpbd", text: "xpbd (stiff joints)" }),
      el("option", { value: "avbd", text: "avbd (stacks)" }),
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

    panePhysics.append(
      el("div", { class: "field-row" }, el("label", { for: "sim-solver", text: "Rigid solver" }), solverSelect),
      el("div", { class: "field-row" }, el("label", { for: "sim-soft-solver", text: "Soft solver" }), softSelect),
      vec3Control("Gravity (m/s^2)", sim.gravity, 0.5, (gravity) => saveSim({ gravity })),
      sliderControl({ label: "Substeps", value: sim.substeps, min: 1, max: 16, step: 1, format: (v) => String(v), onInput: (substeps) => saveSim({ substeps: Math.round(substeps) }) }),
      sliderControl({ label: "Iterations", value: sim.iterations, min: 1, max: 16, step: 1, format: (v) => String(v), onInput: (iterations) => saveSim({ iterations: Math.round(iterations) }) }),
      sliderControl({ label: "Global friction", value: sim.global_friction, min: 0, max: 1.5, step: 0.02, onInput: (global_friction) => saveSim({ global_friction }) }),
      sliderControl({ label: "Rolling friction", value: sim.rolling_friction, min: 0, max: 0.5, step: 0.01, onInput: (rolling_friction) => saveSim({ rolling_friction }) }),
      sliderControl({ label: "Damping", value: sim.damping, min: 0, max: 0.5, step: 0.01, onInput: (damping) => saveSim({ damping }) }),
      el("label", { class: "check-row" }, el("span", { text: "Allow sleeping" }), sleepCheck),
    );
  }

  function renderRenderInspector() {
    paneRender.innerHTML = "";
    const r = doc.render;
    const saveRender = (patch) => {
      editor.updateRender(JSON.stringify({ ...doc.render, ...patch }));
      syncDoc();
    };
    const algoSelect = el("select", { id: "render-algo" },
      el("option", { value: "shaded", text: "Shaded (Phong + Rim)" }),
      el("option", { value: "flat", text: "Flat facets" }),
      el("option", { value: "wireframe", text: "Wireframe" }),
      el("option", { value: "normals", text: "Surface normals" }),
      el("option", { value: "contacts", text: "Sleep / velocity debug" }),
      el("option", { value: "tet-wireframe", text: "Tet wireframe x-ray" }),
    );
    algoSelect.value = r.algorithm;
    algoSelect.addEventListener("change", () => saveRender({ algorithm: algoSelect.value }));

    const toggleRow = (label, key) => {
      const box = el("input", { type: "checkbox" });
      box.checked = Boolean(r[key]);
      box.addEventListener("change", () => saveRender({ [key]: box.checked }));
      return el("label", { class: "check-row" }, el("span", { text: label }), box);
    };

    const preview = el("textarea", { class: "api-box", rows: 5, readonly: true });
    preview.value = editor.exportPrettyJson();

    paneRender.append(
      el("div", { class: "field-row" }, el("label", { for: "render-algo", text: "Algorithm" }), algoSelect),
      sliderControl({ label: "Ambient light", value: r.ambient, min: 0.05, max: 0.85, step: 0.02, onInput: (ambient) => saveRender({ ambient }) }),
      sliderControl({ label: "Light azimuth", value: r.light_azimuth_deg, min: -180, max: 180, step: 2, format: (v) => `${v.toFixed(0)} deg`, onInput: (light_azimuth_deg) => saveRender({ light_azimuth_deg }) }),
      sliderControl({ label: "Light elevation", value: r.light_elevation_deg, min: 10, max: 85, step: 1, format: (v) => `${v.toFixed(0)} deg`, onInput: (light_elevation_deg) => saveRender({ light_elevation_deg }) }),
      toggleRow("Show grid", "show_grid"),
      toggleRow("Show XYZ axes", "show_axes"),
      toggleRow("Show velocity vectors", "show_velocities"),
      toggleRow("Show tet wireframe", "show_tets"),
      el("p", { class: "section-label", text: "Reusable File & Software / AI API" }),
      el("div", { class: "btn-row" },
        el("button", { type: "button", class: "btn btn-primary", text: "Download JSON", onclick: () => exportSceneFile() }),
        el("button", {
          type: "button",
          class: "btn",
          text: "Copy Schema",
          onclick: async () => {
            await navigator.clipboard?.writeText(Editor.studioSchemaJson()).catch(() => {});
            showToast("Copied AI/software schema manifest");
          },
        }),
      ),
      preview,
    );
  }

  function exportSceneFile() {
    const slug = (doc.name || "scene").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "scene";
    downloadText(`${slug}.dimension.json`, editor.exportPrettyJson());
    showToast(`Exported ${slug}.dimension.json`);
  }

  function renderAll() {
    renderTree();
    renderObjectInspector();
    renderModelInspector();
    renderPhysicsInspector();
    renderRenderInspector();
    updateHud();
  }

  // --- Import Dialog & Drag-and-Drop ---
  const importDialog = document.getElementById("import-dialog");
  const importFormat = document.getElementById("import-format");
  const importText = document.getElementById("import-text");
  const importStatus = document.getElementById("import-status");
  let pendingBinary = null;
  let pendingName = "Imported Asset";

  function openImportDialog(format = "stl") {
    importFormat.value = format;
    importStatus.textContent = "";
    importDialog.showModal();
  }

  function applyImportedBytes(fmt, textOrBytes, name) {
    let message = "";
    if (fmt === "stl") {
      const bytes = textOrBytes instanceof Uint8Array ? textOrBytes : new TextEncoder().encode(textOrBytes);
      const rep = JSON.parse(editor.importStl(bytes, name));
      selectedId = rep.root_id;
      message = `Imported STL '${name}' (${rep.added_nodes} node)`;
    } else if (fmt === "obj") {
      const rep = JSON.parse(editor.importObj(textOrBytes, name));
      selectedId = rep.root_id;
      message = `Imported OBJ '${name}' (${rep.added_nodes} node)`;
    } else if (fmt === "urdf") {
      const rep = JSON.parse(editor.importUrdf(textOrBytes));
      selectedId = rep.root_id;
      message = `Imported URDF (${rep.added_nodes} links, ${rep.added_joints} joints)`;
    } else if (fmt === "usda") {
      const rep = JSON.parse(editor.importUsda(textOrBytes));
      selectedId = rep.root_id;
      message = `Imported USDA (${rep.added_nodes} prims)`;
    } else {
      editor.importJson(textOrBytes);
      message = "Loaded scene file";
    }
    viewport.meshCache.clear();
    syncDoc();
    renderAll();
    showToast(message);
    setTip(message);
  }

  document.getElementById("btn-import").addEventListener("click", () => openImportDialog("stl"));
  document.getElementById("import-close").addEventListener("click", () => importDialog.close());
  document.getElementById("import-cancel").addEventListener("click", () => importDialog.close());
  document.getElementById("btn-sample-stl").addEventListener("click", () => {
    pendingBinary = null;
    pendingName = "Wedge STL";
    importFormat.value = "stl";
    importText.value = Editor.sampleStl();
  });
  document.getElementById("btn-sample-obj").addEventListener("click", () => {
    pendingBinary = null;
    pendingName = "Prism OBJ";
    importFormat.value = "obj";
    importText.value = Editor.sampleObj();
  });
  document.getElementById("btn-sample-urdf").addEventListener("click", () => {
    pendingBinary = null;
    importFormat.value = "urdf";
    importText.value = Editor.sampleUrdf();
  });
  document.getElementById("btn-sample-usda").addEventListener("click", () => {
    pendingBinary = null;
    importFormat.value = "usda";
    importText.value = Editor.sampleUsda();
  });
  document.getElementById("import-file").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    pendingName = file.name.replace(/\.[^.]+$/, "");
    const lower = file.name.toLowerCase();
    if (lower.endsWith(".stl")) {
      importFormat.value = "stl";
      pendingBinary = new Uint8Array(await file.arrayBuffer());
      importText.value = `[Binary/ASCII STL file loaded: ${file.name} (${pendingBinary.byteLength} bytes)]`;
    } else {
      pendingBinary = null;
      if (lower.endsWith(".obj")) importFormat.value = "obj";
      else if (lower.endsWith(".urdf") || lower.endsWith(".xml")) importFormat.value = "urdf";
      else if (lower.endsWith(".usda") || lower.endsWith(".usd")) importFormat.value = "usda";
      else importFormat.value = "json";
      importText.value = await file.text();
    }
    importStatus.textContent = `Ready to import ${file.name}`;
  });
  document.getElementById("import-apply").addEventListener("click", () => {
    try {
      applyImportedBytes(importFormat.value, pendingBinary || importText.value, pendingName);
      pendingBinary = null;
      importDialog.close();
    } catch (err) {
      importStatus.textContent = `Error: ${err.message || err}`;
    }
  });

  // Drag-and-drop onto viewport
  dropzone.addEventListener("dragover", (e) => { e.preventDefault(); dropzone.classList.add("drag-over"); });
  dropzone.addEventListener("dragleave", () => dropzone.classList.remove("drag-over"));
  dropzone.addEventListener("drop", async (e) => {
    e.preventDefault();
    dropzone.classList.remove("drag-over");
    const file = e.dataTransfer?.files?.[0];
    if (!file) return;
    const lower = file.name.toLowerCase();
    const stem = file.name.replace(/\.[^.]+$/, "");
    try {
      if (lower.endsWith(".stl")) applyImportedBytes("stl", new Uint8Array(await file.arrayBuffer()), stem);
      else if (lower.endsWith(".obj")) applyImportedBytes("obj", await file.text(), stem);
      else if (lower.endsWith(".urdf") || lower.endsWith(".xml")) applyImportedBytes("urdf", await file.text(), stem);
      else if (lower.endsWith(".usda") || lower.endsWith(".usd")) applyImportedBytes("usda", await file.text(), stem);
      else applyImportedBytes("json", await file.text(), stem);
    } catch (err) {
      showToast(`Drop failed: ${err.message || err}`);
    }
  });

  // --- Tutorial Dialog ---
  const tutorialDialog = document.getElementById("tutorial-dialog");
  function renderTutorial() {
    const step = TUTORIAL_STEPS[tutorialStep];
    document.getElementById("tutorial-progress").textContent = `Step ${tutorialStep + 1} of ${TUTORIAL_STEPS.length}`;
    document.getElementById("tutorial-title").textContent = step.title;
    document.getElementById("tutorial-body").textContent = step.body;
    const list = document.getElementById("tutorial-bullets");
    list.innerHTML = "";
    for (const bullet of step.bullets) list.append(el("li", { text: bullet }));
    document.getElementById("tutorial-try").textContent = step.actionLabel;
    document.getElementById("tutorial-prev").disabled = tutorialStep === 0;
    document.getElementById("tutorial-next").textContent = tutorialStep === TUTORIAL_STEPS.length - 1 ? "Done" : "Next";
  }
  document.getElementById("btn-tutorial").addEventListener("click", () => {
    tutorialStep = 0;
    renderTutorial();
    tutorialDialog.showModal();
  });
  document.getElementById("tutorial-close").addEventListener("click", () => tutorialDialog.close());
  document.getElementById("tutorial-prev").addEventListener("click", () => {
    if (tutorialStep > 0) { tutorialStep -= 1; renderTutorial(); }
  });
  document.getElementById("tutorial-next").addEventListener("click", () => {
    if (tutorialStep < TUTORIAL_STEPS.length - 1) { tutorialStep += 1; renderTutorial(); }
    else tutorialDialog.close();
  });
  document.getElementById("tutorial-try").addEventListener("click", () => {
    const step = TUTORIAL_STEPS[tutorialStep];
    step.action({ loadPreset, setTool, switchTab });
    tutorialDialog.close();
  });

  // --- Topbar & Tree Controls ---
  mode3dBtn.addEventListener("click", () => { editor.setMode("3d"); syncDoc(); renderAll(); });
  mode2dBtn.addEventListener("click", () => { editor.setMode("2d"); syncDoc(); renderAll(); });
  presetSelect.addEventListener("change", () => loadPreset(presetSelect.value));
  playBtn.addEventListener("click", () => setPlaying(!playing));
  document.getElementById("btn-step").addEventListener("click", () => {
    setPlaying(false);
    editor.step(doc.sim.dt || 1 / 60);
    updateHud();
  });
  document.getElementById("btn-reset").addEventListener("click", () => {
    editor.reset();
    updateHud();
    showToast("Reset scene to start pose");
  });
  document.getElementById("btn-export").addEventListener("click", exportSceneFile);
  document.getElementById("btn-share").addEventListener("click", async () => {
    const encoded = encodeShare(editor.exportJson());
    const nextUrl = `${window.location.pathname}?scene=${encoded}`;
    window.history.replaceState(null, "", nextUrl);
    await navigator.clipboard?.writeText(window.location.href).catch(() => {});
    showToast("Share link copied to URL");
  });
  document.getElementById("btn-expand-all").addEventListener("click", () => { collapsedFolders.clear(); renderTree(); });
  document.getElementById("btn-collapse-all").addEventListener("click", () => {
    for (const key of ["cat-Environment", "cat-Rigid Bodies", "cat-Models & Soft Tets", "cat-Fluids, Springs & Rods", "cat-Joints"]) {
      collapsedFolders.add(key);
    }
    renderTree();
  });
  document.getElementById("btn-add-model").addEventListener("click", () => switchTab("model"));

  for (const btn of document.querySelectorAll("[data-add]")) {
    btn.addEventListener("click", () => {
      selectedId = editor.addNode(btn.dataset.add);
      syncDoc();
      renderAll();
      showToast(`Added ${btn.dataset.add}`);
    });
  }
  for (const btn of document.querySelectorAll("[data-tool]")) {
    btn.addEventListener("click", () => setTool(btn.dataset.tool));
  }
  for (const tab of ["object", "model", "physics", "render"]) {
    document.getElementById(`tab-${tab}`).addEventListener("click", () => switchTab(tab));
  }

  // --- Self-Describing Software / Future AI API ---
  window.DimensionStudio = {
    getSchema: () => JSON.parse(Editor.studioSchemaJson()),
    getState: () => JSON.parse(editor.exportJson()),
    getStats: () => JSON.parse(editor.statsJson()),
    exportScene: () => editor.exportPrettyJson(),
    loadScene: (jsonOrObj) => {
      const text = typeof jsonOrObj === "string" ? jsonOrObj : JSON.stringify(jsonOrObj);
      editor.importJson(text);
      viewport.meshCache.clear();
      syncDoc();
      renderAll();
    },
    applyCommand: (cmd) => {
      if (!cmd || !cmd.type) throw new Error("command requires a 'type' field");
      switch (cmd.type) {
        case "load_preset": loadPreset(cmd.name); break;
        case "set_mode": editor.setMode(cmd.mode); syncDoc(); renderAll(); break;
        case "add_node": selectedId = editor.addNode(cmd.kind); syncDoc(); renderAll(); break;
        case "add_model": selectedId = editor.addBuiltinModel(cmd.name); viewport.meshCache.clear(); syncDoc(); renderAll(); break;
        case "tetrahedralize":
          editor.tetrahedralizeNode(cmd.id ?? selectedId, cmd.resolution ?? 5, Boolean(cmd.simulate_soft));
          syncDoc(); renderAll(); break;
        case "smooth_mesh":
          editor.smoothNode(cmd.id ?? selectedId, cmd.iterations ?? 2, cmd.lambda ?? 0.35);
          viewport.invalidateMesh(cmd.id ?? selectedId); syncDoc(); renderAll(); break;
        case "scale_mesh":
          editor.scaleNodeMesh(cmd.id ?? selectedId, cmd.factor ?? 1.0, Boolean(cmd.center));
          viewport.invalidateMesh(cmd.id ?? selectedId); syncDoc(); renderAll(); break;
        case "set_position": {
          const n = doc.nodes.find((item) => item.id === (cmd.id ?? selectedId));
          if (n && Array.isArray(cmd.position)) updateNode({ ...n, position: cmd.position });
          break;
        }
        case "set_rotation": {
          const n = doc.nodes.find((item) => item.id === (cmd.id ?? selectedId));
          if (n && Array.isArray(cmd.rotation_deg)) updateNode({ ...n, rotation_deg: cmd.rotation_deg });
          break;
        }
        case "set_solver": editor.updateSim(JSON.stringify({ ...doc.sim, solver: cmd.solver })); syncDoc(); renderPhysicsInspector(); break;
        case "set_render": editor.updateRender(JSON.stringify({ ...doc.render, algorithm: cmd.algorithm })); syncDoc(); renderRenderInspector(); break;
        case "play": setPlaying(true); break;
        case "pause": setPlaying(false); break;
        case "step": setPlaying(false); editor.step(doc.sim.dt || 1 / 60); updateHud(); break;
        case "reset": editor.reset(); updateHud(); break;
        default: throw new Error(`unknown command type: ${cmd.type}`);
      }
      return JSON.parse(editor.statsJson());
    },
  };

  // Restore ?scene= link if present
  const shared = new URLSearchParams(window.location.search).get("scene");
  if (shared) {
    try {
      editor.importJson(decodeShare(shared));
      viewport.meshCache.clear();
      syncDoc();
      showToast("Loaded shared scene");
    } catch {
      showToast("Could not decode shared scene link");
    }
  }

  renderAll();
  document.documentElement.setAttribute("data-ready", "true");

  let lastFrame = performance.now();
  function tick(now) {
    const dt = Math.min(0.033, Math.max(0.001, (now - lastFrame) / 1000));
    lastFrame = now;
    if (playing) editor.step(Math.min(dt, doc.sim.dt || 1 / 60));
    viewport.render(editor, editor.bodyState(), doc.render, selectedId, {
      waterParticles: editor.waterParticles(),
      springs: editor.springSegments(),
      softSurfaces: editor.softSurfaces(),
      tetEdges: (doc.render.show_tets || doc.render.algorithm === "tet-wireframe") ? editor.tetEdges() : null,
    });
    updateHud();
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
}

main().catch((err) => {
  console.error("Studio failed to start:", err);
  document.body.innerHTML = `<pre style="padding:2rem;color:#b91c1c;">Studio failed to start:\n${err}</pre>`;
});
