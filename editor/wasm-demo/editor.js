// Dimension Studio standalone SPA:
// - Desktop Menu Bar (File / Edit / View / Scene / Help) + colorful vibrant UI/UX
// - Switchable WebGPU / WebGL2 viewport with Rust procedural albedo + bump textures
// - Collapsible nested Scene Tree with crisp SVG icons & parent-child branching
// - True 2D & 3D scenes with Drag 2D constraint, Draw Path for stiff URDF robot, and Cut tool
// - Lights, Cameras, Stick Figure muscles, Voxel CSG booleans + Soft Tet conversion
// - Built-in Contact Clusters & Simulation Islands overlays
// - Pure-Rust Offline Mist Render dialog with PNG download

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
const TEXTURE_KINDS = ["none", "noise", "checker", "wood", "brick", "grid"];
const CSG_SHAPES = ["box", "sphere", "cylinder", "torus"];

const PRESET_CAMERAS = {
  "friction-ramp": { yaw: 0.54, pitch: 0.36, distance: 8.6, target: [0.0, 1.1, 0.0] },
  "soft-tet-drop": { yaw: 0.45, pitch: 0.28, distance: 5.4, target: [0.1, 1.25, 0.0] },
  "water-and-thin": { yaw: 0.42, pitch: 0.3, distance: 6.4, target: [0.1, 1.2, 0.0] },
  "springs-and-rods": { cx: 0.3, cy: 1.9, zoom: 86 },
  "2d-playground": { cx: 0.0, cy: 1.7, zoom: 82 },
  "box-stack": { yaw: 0.35, pitch: 0.28, distance: 8.6, target: [-0.4, 1.5, 0.0] },
  "robot-arm": { yaw: 0.52, pitch: 0.26, distance: 3.9, target: [0.35, 0.78, 0.0] },
  "stick-figure": { yaw: 0.28, pitch: 0.22, distance: 4.5, target: [0.0, 1.25, 0.0] },
  "voxel-booleans": { yaw: 0.46, pitch: 0.32, distance: 5.2, target: [0.0, 1.0, 0.0] },
  "usd-stage": { yaw: 0.55, pitch: 0.36, distance: 4.8, target: [0.0, 0.75, 0.0] },
  sandbox: { yaw: 0.52, pitch: 0.36, distance: 5.5, target: [0.0, 0.85, 0.0] },
};

const TUTORIAL_STEPS = [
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

function svgIcon(kind, color = "#6366f1") {
  const NS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", color);
  svg.setAttribute("stroke-width", "1.6");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  const add = (tag, attrs) => {
    const p = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) p.setAttribute(k, String(v));
    svg.append(p);
  };
  switch (kind) {
    case "sphere": add("circle", { cx: 8, cy: 8, r: 5.5 }); break;
    case "light":
      add("circle", { cx: 8, cy: 8, r: 3 });
      add("path", { d: "M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M12.6 3.4l-1.4 1.4M4.8 11.2l-1.4 1.4" });
      break;
    case "camera":
      add("rect", { x: 2, y: 4.5, width: 8.5, height: 7, rx: 1.5 });
      add("path", { d: "M10.5 6.8l3.5-2v6.4l-3.5-2z" });
      break;
    case "stickfigure":
      add("circle", { cx: 8, cy: 3.3, r: 1.6 });
      add("path", { d: "M8 5v4.8M4.2 6.8L8 6l3.8.8M8 9.8l-2.6 4.4M8 9.8l2.6 4.4" });
      break;
    case "voxelcsg":
      add("path", { d: "M8 2l5.5 3v6L8 14l-5.5-3V5L8 2zM8 8l5.5-3M8 8L2.5 5M8 8v6" });
      break;
    case "water": add("path", { d: "M8 2.2C6 5.4 4 7.8 4 10a4 4 0 0 0 8 0c0-2.2-2-4.6-4-7.8z" }); break;
    case "spring": add("path", { d: "M8 2v2l3 1.4-6 2 6 2-6 2L8 12.8V14" }); break;
    case "rod": add("path", { d: "M3 13L13 3" }); add("circle", { cx: 3, cy: 13, r: 1.4 }); add("circle", { cx: 13, cy: 3, r: 1.4 }); break;
    case "thin": add("path", { d: "M2.5 6.5c3-2 8 2 11 0v4.5c-3 2-8-2-11 0z" }); break;
    case "ground": add("path", { d: "M1.5 11.5h13M3.5 13.5h9M5.5 11.5l1.5-2M9 11.5l1.5-2" }); break;
    case "group": add("path", { d: "M2 4.5h4l1.5 2H14v6.5a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" }); break;
    case "mesh": add("path", { d: "M8 2.2L13.5 12H2.5L8 2.2zM8 2.2v9.8M5.2 7.2h5.6" }); break;
    case "capsule":
    case "cylinder": add("rect", { x: 5, y: 2.2, width: 6, height: 11.6, rx: 3 }); break;
    default: add("rect", { x: 3, y: 3, width: 10, height: 10, rx: 1.5 }); break;
  }
  return el("span", { class: "tree-icon" }, svg);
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
  let lastOverlayTick = 0;
  let cachedDebugOverlays = null;
  const collapsedFolders = new Set();

  const canvas = document.getElementById("viewport-canvas");
  const webgpuCanvas = document.getElementById("viewport-webgpu");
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

  function setTip(text) { commentText.textContent = text; }
  function showToast(msg) {
    toastEl.textContent = msg;
    toastEl.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastEl.hidden = true; }, 2600);
  }

  function applyProceduralTexture(kind) {
    const texKind = TEXTURE_KINDS.includes(kind) ? kind : "noise";
    const albedo = Editor.proceduralTextureRgba(texKind, 64);
    const bump = Editor.proceduralBumpRgba(texKind, 64);
    viewport.syncProceduralTexture(texKind, albedo, bump, 64);
  }

  const viewport = new Viewport3D(canvas, webgpuCanvas, overlay, {
    onSelect: (id) => {
      selectedId = id;
      const node = doc.nodes.find((n) => n.id === id);
      if (node?.comment) setTip(`${node.name}: ${node.comment}`);
      if (node?.texture) applyProceduralTexture(node.texture);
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
    onDragStart: (x, y) => {
      const hit = editor.beginDrag2d(x, y);
      if (hit) {
        selectedId = hit;
        renderTree();
        return true;
      }
      return false;
    },
    onDragMove: (x, y) => editor.moveDrag2d(x, y),
    onDragEnd: () => editor.endDrag2d(),
    onAddWaypoint: (wp) => {
      editor.appendRobotWaypoint(wp[0], Math.max(0.25, wp[1]), wp[2]);
      syncDoc();
      showToast(`Added path waypoint (${wp[0].toFixed(2)}, ${Math.max(0.25, wp[1]).toFixed(2)})`);
    },
    onBackendChange: (name) => {
      document.getElementById("hud-backend").textContent = name;
    },
  });
  applyProceduralTexture("noise");
  viewport.setBackendPreference(doc.render.backend || "auto").catch(() => {});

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
    document.getElementById("hud-backend").textContent = viewport.backendName;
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
    for (const c of [canvas, webgpuCanvas]) {
      if (!c) continue;
      c.classList.toggle("tool-cut", name === "cut");
      c.classList.toggle("tool-drag", name === "drag");
      c.classList.toggle("tool-path", name === "path");
    }
    for (const btn of document.querySelectorAll("[data-tool]")) {
      const active = btn.dataset.tool === name;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
    const tips = {
      cut: "Cut mode: drag a line across any soft sheet, tet body, spring coil, or rod chain.",
      drag: "Drag 2D mode: grab and pull any dynamic body with a live spring constraint.",
      path: "Path mode: click in the viewport to append waypoints for the stiff URDF robot arm.",
      select: "Drag to orbit (3D) or pan (2D). Drop .stl, .obj, .urdf, .usda, or .json files onto the viewport.",
    };
    setTip(tips[name] || tips.select);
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
    cachedDebugOverlays = null;
    applyPresetCamera(preset);
    syncDoc();
    if (viewport.mode === "3d" && viewport.tool === "drag") setTool("select");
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
    if (t === "light" || t === "camera") return "Lights & Cameras";
    if (t === "mesh" || t === "thin" || t === "voxelcsg") return "Models & Soft Tets";
    if (t === "water" || t === "spring" || t === "rod") return "Fluids, Springs & Rods";
    return "Rigid Bodies";
  }

  const iconStroke = (kind, hex) => {
    if (kind === "light") return "#d97706";
    if (kind === "camera") return "#0891b2";
    return hex || "#6366f1";
  };

  function buildNodeItem(node, childrenByParent) {
    const children = childrenByParent.get(node.id) || [];
    const key = `node-${node.id}`;
    const hasKids = children.length > 0;
    const isCollapsed = collapsedFolders.has(key);
    const kindType = node.kind?.type || "item";
    const tetCount = kindType === "mesh" ? (node.kind.tets?.length || 0) : 0;
    const shortKind = {
      ground: "gnd", group: "grp", box: "box", sphere: "sph", capsule: "cap", cylinder: "cyl",
      mesh: "mesh", water: "h2o", spring: "spr", rod: "rod", thin: "thin",
      light: "lgt", camera: "cam", stickfigure: "rig", voxelcsg: "csg",
    };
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
          if (node.texture) applyProceduralTexture(node.texture);
          renderTree();
          renderObjectInspector();
          renderModelInspector();
        },
      },
      toggle,
      svgIcon(kindType, iconStroke(kindType, node.color)),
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
    treeList.replaceChildren();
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
      ["Lights & Cameras", []],
      ["Rigid Bodies", []],
      ["Models & Soft Tets", []],
      ["Fluids, Springs & Rods", []],
    ]);
    for (const node of roots) {
      buckets.get(categoryForNode(node)).push(buildNodeItem(node, childrenByParent));
    }

    const folderColors = {
      Environment: "#64748b",
      "Lights & Cameras": "#0891b2",
      "Rigid Bodies": "#4f46e5",
      "Models & Soft Tets": "#db2777",
      "Fluids, Springs & Rods": "#0d9488",
    };
    const folderGlyphs = {
      Environment: "E",
      "Lights & Cameras": "L",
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
            el("span", { class: "tree-glyph", style: "background:#d97706", text: "J" }),
            el("span", { class: "tree-label", text: j.name }),
            el("span", { class: "tree-meta", text: j.kind }),
          ),
        ),
      );
      topFolders.push(buildFolder("cat-Joints", "Joints", "J", "#d97706", jointItems));
    }

    treeList.append(buildFolder("root-scene", doc.name || "Scene", "S", "#6366f1", topFolders));
  }

  function renderObjectInspector() {
    paneObject.replaceChildren();
    const node = doc.nodes.find((n) => n.id === selectedId);
    if (!node) {
      paneObject.append(el("p", { class: "note-box", text: "Select any item in the Scene Tree or viewport to edit its exact position, texture, material, and metadata." }));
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

    const texSelect = el("select", { id: "obj-texture" }, ...TEXTURE_KINDS.map((t) => el("option", { value: t, text: t })));
    texSelect.value = node.texture || "noise";
    texSelect.addEventListener("change", () => {
      patchNode(node.id, (n) => ({ ...n, texture: texSelect.value }));
      applyProceduralTexture(texSelect.value);
    });

    paneObject.append(
      el("div", { class: "field-row" }, el("label", { for: "obj-name", text: "Name" }), nameInput),
      el("div", { class: "field-row" }, el("label", { for: "obj-role", text: "Role" }), roleInput),
      el("p", { class: "section-label", text: "Color & Procedural Texture" }),
      swatches,
      el("div", { class: "field-row" }, el("label", { for: "obj-texture", text: "Texture" }), texSelect),
      sliderControl({ label: "Bump scale", value: node.bump_scale ?? 0.35, min: 0, max: 1.5, step: 0.05, onInput: (bump_scale) => patchNode(node.id, (n) => ({ ...n, bump_scale })) }),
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
    if (k?.type === "light") {
      const lKind = el("select", { id: "light-kind" }, ...["point", "directional", "spot"].map((opt) => el("option", { value: opt, text: opt })));
      lKind.value = k.kind || "point";
      lKind.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, kind: lKind.value } })));
      paneObject.append(
        el("p", { class: "section-label", text: "Light Settings" }),
        el("div", { class: "field-row" }, el("label", { for: "light-kind", text: "Light type" }), lKind),
        sliderControl({ label: "Intensity", value: k.intensity ?? 1.5, min: 0.1, max: 6.0, step: 0.1, onInput: (intensity) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, intensity } })) }),
        sliderControl({ label: "Range (m)", value: k.range ?? 16, min: 2, max: 40, step: 1, format: (v) => v.toFixed(0), onInput: (range) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, range } })) }),
      );
    } else if (k?.type === "camera") {
      paneObject.append(
        el("p", { class: "section-label", text: "Camera Settings" }),
        sliderControl({ label: "FOV (deg)", value: k.fov_deg ?? 45, min: 25, max: 90, step: 1, format: (v) => v.toFixed(0), onInput: (fov_deg) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, fov_deg } })) }),
        vec3Control("Look target", k.target || [0, 1, 0], 0.2, (target) => {
          patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, target } }));
          renderObjectInspector();
        }),
        el("button", {
          type: "button",
          class: "btn btn-primary btn-full",
          text: "Look Through Camera",
          onclick: () => {
            const dx = node.position[0] - k.target[0];
            const dy = node.position[1] - k.target[1];
            const dz = node.position[2] - k.target[2];
            const dist = Math.max(1.8, Math.hypot(dx, dy, dz));
            viewport.camera = {
              target: [...k.target],
              distance: dist,
              yaw: Math.atan2(dx, dz),
              pitch: Math.max(-1.2, Math.min(1.2, Math.asin(dy / dist))),
            };
            showToast(`Viewing through ${node.name}`);
          },
        }),
      );
    } else if (k?.type === "stickfigure") {
      paneObject.append(
        el("p", { class: "section-label", text: "Muscle Drivers" }),
        sliderControl({ label: "Arm muscle", value: k.muscle_arm ?? 0.5, min: -1, max: 1, step: 0.05, onInput: (muscle_arm) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, muscle_arm } })) }),
        sliderControl({ label: "Leg muscle", value: k.muscle_leg ?? 0.2, min: -1, max: 1, step: 0.05, onInput: (muscle_leg) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, muscle_leg } })) }),
        sliderControl({ label: "Joint stiffness", value: k.stiffness ?? 42, min: 8, max: 100, step: 2, format: (v) => v.toFixed(0), onInput: (stiffness) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, stiffness } })) }),
      );
    } else if (k?.type === "voxelcsg") {
      const opSel = el("select", { id: "csg-op" }, ...["union", "subtract", "intersect"].map((o) => el("option", { value: o, text: o })));
      opSel.value = k.op || "subtract";
      opSel.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, op: opSel.value } })));
      const aSel = el("select", { id: "csg-a" }, ...CSG_SHAPES.map((s) => el("option", { value: s, text: s })));
      aSel.value = k.shape_a || "box";
      aSel.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, shape_a: aSel.value } })));
      const bSel = el("select", { id: "csg-b" }, ...CSG_SHAPES.map((s) => el("option", { value: s, text: s })));
      bSel.value = k.shape_b || "sphere";
      bSel.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, shape_b: bSel.value } })));
      paneObject.append(
        el("p", { class: "section-label", text: "Voxel CSG Booleans" }),
        el("div", { class: "field-row" }, el("label", { for: "csg-op", text: "Operation" }), opSel),
        el("div", { class: "field-row" }, el("label", { for: "csg-a", text: "Shape A" }), aSel),
        el("div", { class: "field-row" }, el("label", { for: "csg-b", text: "Shape B" }), bSel),
        sliderControl({ label: "Smooth passes", value: k.smooth_passes ?? 0, min: 0, max: 4, step: 1, format: (v) => String(v), onInput: (smooth_passes) => patchNode(node.id, (n) => ({ ...n, kind: { ...n.kind, smooth_passes: Math.round(smooth_passes) } })) }),
        el("button", {
          type: "button",
          class: "btn btn-primary btn-full",
          text: "Convert to Soft Tet",
          onclick: () => {
            try {
              const res = JSON.parse(editor.convertVoxelToSoft(node.id, 4));
              viewport.invalidateMesh(node.id);
              syncDoc();
              renderAll();
              showToast(`Converted to ${res.tet_count} soft tetrahedra`);
            } catch (err) {
              showToast(String(err));
            }
          },
        }),
      );
    } else if (k?.type === "water") {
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

    if (node.role === "urdf-link" || node.name.startsWith("Robot:")) {
      paneObject.append(
        el("p", { class: "section-label", text: "URDF Path Control (Stiff PD)" }),
        el("div", { class: "btn-row" },
          el("button", { type: "button", class: "btn btn-accent", text: "Draw Path", onclick: () => setTool("path") }),
          el("button", {
            type: "button",
            class: "btn",
            text: "Preset Arc",
            onclick: () => {
              editor.setRobotWaypointsJson(JSON.stringify([[0.85, 0.95, 0.0], [0.62, 1.48, 0.25], [0.18, 1.32, 0.45], [0.72, 0.72, -0.25]]));
              syncDoc();
              showToast("Loaded arc waypoint path");
            },
          }),
        ),
        el("button", {
          type: "button",
          class: "btn btn-full",
          text: "Clear Path",
          onclick: () => { editor.clearRobotWaypoints(); syncDoc(); showToast("Cleared robot waypoints"); },
        }),
      );
    }

    const dynCheck = el("input", { id: "obj-dynamic", type: "checkbox" });
    dynCheck.checked = Boolean(node.physics.dynamic);
    dynCheck.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, dynamic: dynCheck.checked } })));
    const asymCheck = el("input", { id: "obj-asym", type: "checkbox" });
    asymCheck.checked = Boolean(node.physics.asymmetric_friction);
    asymCheck.addEventListener("change", () => {
      patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, asymmetric_friction: asymCheck.checked } }));
      renderObjectInspector();
    });
    const noteArea = el("textarea", { rows: 2, placeholder: "Descriptive note for humans and AI..." });
    noteArea.value = node.comment || "";
    noteArea.addEventListener("change", () => patchNode(node.id, (n) => ({ ...n, comment: noteArea.value })));

    paneObject.append(
      el("p", { class: "section-label", text: "Physics Material" }),
      el("label", { class: "check-row" }, el("span", { text: "Dynamic body" }), dynCheck),
      sliderControl({ label: "Mass (kg)", value: node.physics.mass, min: 0.1, max: 20, step: 0.1, onInput: (mass) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mass } })) }),
      sliderControl({ label: "Friction (μ)", value: node.physics.friction, min: 0, max: 1.5, step: 0.02, onInput: (friction) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, friction } })) }),
      sliderControl({ label: "Restitution", value: node.physics.restitution, min: 0, max: 1.0, step: 0.02, onInput: (restitution) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, restitution } })) }),
      el("label", { class: "check-row" }, el("span", { text: "Asymmetric friction" }), asymCheck),
    );
    if (node.physics.asymmetric_friction) {
      paneObject.append(
        sliderControl({ label: "mu forward (+X)", value: node.physics.mu_forward ?? 0.15, min: 0, max: 1.5, step: 0.02, onInput: (mu_forward) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mu_forward } })) }),
        sliderControl({ label: "mu backward (-X)", value: node.physics.mu_backward ?? 0.85, min: 0, max: 1.5, step: 0.02, onInput: (mu_backward) => patchNode(node.id, (n) => ({ ...n, physics: { ...n.physics, mu_backward } })) }),
      );
    }

    paneObject.append(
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
    paneModel.replaceChildren();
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
          } catch (err) { showToast(String(err)); }
        },
      }));
    }
    paneModel.append(
      el("p", { class: "section-label", text: "Add Built-In Watertight Model" }),
      addGrid,
      el("div", { class: "btn-row" },
        el("button", { type: "button", class: "btn btn-accent", text: "Load STL / OBJ", onclick: () => openImportDialog("stl") }),
        el("button", {
          type: "button",
          class: "btn",
          text: "Sample STL",
          onclick: () => {
            const rep = JSON.parse(editor.importStl(new TextEncoder().encode(Editor.sampleStl()), "Sample Wedge STL"));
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
      paneModel.append(el("p", { class: "note-box", text: "Select a mesh node (or add Torus, L-Bracket, or an STL file above) to inspect diagnostics, smooth, scale, and tetrahedralize it." }));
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
        el("button", { type: "button", class: "btn", text: "Scale & Center", onclick: () => { editor.scaleNodeMesh(node.id, modelScaleFactor, true); viewport.invalidateMesh(node.id); syncDoc(); renderModelInspector(); } }),
        el("button", { type: "button", class: "btn", text: "Smooth Mesh", onclick: () => { editor.smoothNode(node.id, smoothIters, 0.35); viewport.invalidateMesh(node.id); syncDoc(); renderModelInspector(); } }),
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
            syncDoc(); renderTree(); renderModelInspector(); updateHud();
            showToast(`Generated ${res.tet_count} tetrahedra (q=${res.mean_tet_quality.toFixed(2)})`);
          } catch (err) { showToast(String(err)); }
        },
      }),
    );
  }

  function renderPhysicsInspector() {
    panePhysics.replaceChildren();
    const sim = doc.sim;
    const saveSim = (patch) => {
      editor.updateSim(JSON.stringify({ ...doc.sim, ...patch }));
      syncDoc();
      updateHud();
    };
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
    asymGlobal.addEventListener("change", () => { saveSim({ asymmetric_friction: asymGlobal.checked }); renderPhysicsInspector(); });

    panePhysics.append(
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
      panePhysics.append(
        sliderControl({ label: "mu forward (+X)", value: sim.mu_forward ?? 0.15, min: 0, max: 1.5, step: 0.02, onInput: (mu_forward) => saveSim({ mu_forward }) }),
        sliderControl({ label: "mu backward (-X)", value: sim.mu_backward ?? 0.85, min: 0, max: 1.5, step: 0.02, onInput: (mu_backward) => saveSim({ mu_backward }) }),
      );
    }
  }

  function renderRenderInspector() {
    paneRender.replaceChildren();
    const r = doc.render;
    const saveRender = (patch) => {
      editor.updateRender(JSON.stringify({ ...doc.render, ...patch }));
      syncDoc();
    };
    const backendSel = el("select", { id: "render-backend" },
      el("option", { value: "auto", text: "Auto (WebGPU -> WebGL2)" }),
      el("option", { value: "webgpu", text: "WebGPU" }),
      el("option", { value: "webgl2", text: "WebGL2" }),
    );
    backendSel.value = r.backend || "auto";
    backendSel.addEventListener("change", () => {
      saveRender({ backend: backendSel.value });
      viewport.setBackendPreference(backendSel.value).catch(() => {});
    });

    const algoSelect = el("select", { id: "render-algo" },
      el("option", { value: "shaded", text: "Shaded (Bump + Lights)" }),
      el("option", { value: "flat", text: "Flat facets" }),
      el("option", { value: "wireframe", text: "Wireframe" }),
      el("option", { value: "normals", text: "Surface normals" }),
      el("option", { value: "contacts", text: "Sleep / velocity debug" }),
      el("option", { value: "tet-wireframe", text: "Tet wireframe x-ray" }),
    );
    algoSelect.value = r.algorithm;
    algoSelect.addEventListener("change", () => saveRender({ algorithm: algoSelect.value }));

    const toggleRow = (label, key, id) => {
      const box = el("input", { type: "checkbox", id });
      box.checked = Boolean(r[key]);
      box.addEventListener("change", () => saveRender({ [key]: box.checked }));
      return el("label", { class: "check-row" }, el("span", { text: label }), box);
    };

    const preview = el("textarea", { class: "api-box", rows: 5, readonly: true });
    preview.value = editor.exportPrettyJson();

    paneRender.append(
      el("div", { class: "field-row" }, el("label", { for: "render-backend", text: "Backend" }), backendSel),
      el("div", { class: "field-row" }, el("label", { for: "render-algo", text: "Algorithm" }), algoSelect),
      sliderControl({ label: "Bump intensity", value: r.bump_strength ?? 0.45, min: 0, max: 1.5, step: 0.05, onInput: (bump_strength) => saveRender({ bump_strength }) }),
      sliderControl({ label: "Mist density", value: r.mist_density ?? 0.045, min: 0, max: 0.25, step: 0.01, onInput: (mist_density) => saveRender({ mist_density }) }),
      sliderControl({ label: "Ambient light", value: r.ambient, min: 0.05, max: 0.85, step: 0.02, onInput: (ambient) => saveRender({ ambient }) }),
      sliderControl({ label: "Light azimuth", value: r.light_azimuth_deg, min: -180, max: 180, step: 2, format: (v) => `${v.toFixed(0)} deg`, onInput: (light_azimuth_deg) => saveRender({ light_azimuth_deg }) }),
      sliderControl({ label: "Light elevation", value: r.light_elevation_deg, min: 10, max: 85, step: 1, format: (v) => `${v.toFixed(0)} deg`, onInput: (light_elevation_deg) => saveRender({ light_elevation_deg }) }),
      toggleRow("Show contact clusters", "show_contact_clusters", "chk-clusters"),
      toggleRow("Show simulation islands", "show_islands", "chk-islands"),
      toggleRow("Show lights", "show_lights", "chk-lights"),
      toggleRow("Show cameras", "show_cameras", "chk-cameras"),
      toggleRow("Show grid", "show_grid", "chk-grid"),
      toggleRow("Show XYZ axes", "show_axes", "chk-axes"),
      toggleRow("Show velocity vectors", "show_velocities", "chk-vel"),
      toggleRow("Show tet wireframe", "show_tets", "chk-tets"),
      el("button", { type: "button", class: "btn btn-mist btn-full", text: "Offline Render (Mist)", onclick: openOfflineRender }),
      el("p", { class: "section-label", text: "Reusable File & Software / AI API" }),
      el("div", { class: "btn-row" },
        el("button", { type: "button", class: "btn btn-primary", text: "Download JSON", onclick: exportSceneFile }),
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

  // --- Offline Mist Render Dialog ---
  const offlineDialog = document.getElementById("offline-render-dialog");
  const offlineCanvas = document.getElementById("offline-canvas");
  const offlineStatus = document.getElementById("offline-status");
  const offlineRes = document.getElementById("offline-res");
  const offlineSamples = document.getElementById("offline-samples");
  const offlineMist = document.getElementById("offline-mist");

  function runOfflineMistRender() {
    const [w, h] = offlineRes.value.split("x").map((v) => Number.parseInt(v, 10));
    const spp = Number.parseInt(offlineSamples.value, 10) || 2;
    const mistVal = Number.parseFloat(offlineMist.value) || 0.045;
    editor.updateRender(JSON.stringify({ ...doc.render, mist_density: mistVal }));
    syncDoc();
    const cam = viewport.basis();
    const target = viewport.mode === "2d" ? [viewport.ortho.cx, viewport.ortho.cy, 0] : viewport.camera.target;
    const t0 = performance.now();
    const rgba = editor.renderOfflineRgba(w, h, spp, cam.eye[0], cam.eye[1], cam.eye[2], target[0], target[1], target[2], 45.0);
    offlineCanvas.width = w;
    offlineCanvas.height = h;
    const ctx = offlineCanvas.getContext("2d");
    ctx.putImageData(new ImageData(new Uint8ClampedArray(rgba), w, h), 0, 0);
    const ms = Math.round(performance.now() - t0);
    offlineStatus.textContent = `Rendered ${w} x ${h} at ${spp} spp in ${ms} ms (mist=${mistVal.toFixed(2)})`;
  }

  function openOfflineRender() {
    offlineMist.value = String(doc.render.mist_density ?? 0.045);
    offlineDialog.showModal();
    runOfflineMistRender();
  }

  document.getElementById("btn-offline").addEventListener("click", openOfflineRender);
  document.getElementById("offline-close").addEventListener("click", () => offlineDialog.close());
  document.getElementById("offline-rerender").addEventListener("click", runOfflineMistRender);
  document.getElementById("offline-download").addEventListener("click", () => {
    const link = document.createElement("a");
    link.download = "dimension-studio-mist.png";
    link.href = offlineCanvas.toDataURL("image/png");
    link.click();
  });

  function exportSceneFile() {
    const slug = (doc.name || "scene").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "scene";
    downloadText(`${slug}.dimension.json`, editor.exportPrettyJson());
    showToast(`Exported ${slug}.dimension.json`);
  }

  function showStackIslands() {
    loadPreset("box-stack");
    editor.updateRender(JSON.stringify({ ...doc.render, show_contact_clusters: true, show_islands: true }));
    syncDoc();
    switchTab("render");
    renderRenderInspector();
  }

  function renderAll() {
    renderTree();
    renderObjectInspector();
    renderModelInspector();
    renderPhysicsInspector();
    renderRenderInspector();
    updateHud();
  }

  // --- Desktop Menu Bar ---
  function closeMenus() {
    for (const popup of document.querySelectorAll(".menu-popup")) popup.hidden = true;
    for (const trig of document.querySelectorAll(".menu-trigger")) trig.setAttribute("aria-expanded", "false");
  }
  for (const trig of document.querySelectorAll(".menu-trigger")) {
    trig.addEventListener("click", (e) => {
      e.stopPropagation();
      const target = document.getElementById(`menu-${trig.dataset.menu}`);
      const wasOpen = !target.hidden;
      closeMenus();
      if (!wasOpen) {
        target.hidden = false;
        trig.setAttribute("aria-expanded", "true");
      }
    });
  }
  document.addEventListener("click", closeMenus);
  for (const item of document.querySelectorAll("[data-action]")) {
    item.addEventListener("click", () => {
      closeMenus();
      switch (item.dataset.action) {
        case "new-sandbox": loadPreset("sandbox"); break;
        case "import": openImportDialog("stl"); break;
        case "export": exportSceneFile(); break;
        case "share": document.getElementById("btn-share").click(); break;
        case "offline-render": openOfflineRender(); break;
        case "duplicate": if (selectedId) { selectedId = editor.duplicateNode(selectedId) || selectedId; syncDoc(); renderAll(); } break;
        case "delete": if (selectedId) { editor.deleteNode(selectedId); syncDoc(); renderAll(); } break;
        case "reset-sim": editor.reset(); updateHud(); showToast("Reset simulation"); break;
        case "toggle-clusters":
          editor.updateRender(JSON.stringify({ ...doc.render, show_contact_clusters: !doc.render.show_contact_clusters }));
          syncDoc(); renderRenderInspector(); break;
        case "toggle-islands":
          editor.updateRender(JSON.stringify({ ...doc.render, show_islands: !doc.render.show_islands }));
          syncDoc(); renderRenderInspector(); break;
        case "toggle-tets":
          editor.updateRender(JSON.stringify({ ...doc.render, show_tets: !doc.render.show_tets }));
          syncDoc(); renderRenderInspector(); break;
        case "toggle-backend": {
          const next = viewport.backendName === "WebGPU" ? "webgl2" : "webgpu";
          editor.updateRender(JSON.stringify({ ...doc.render, backend: next }));
          syncDoc(); viewport.setBackendPreference(next).catch(() => {}); renderRenderInspector(); break;
        }
        case "preset-robot": loadPreset("robot-arm"); break;
        case "preset-2d": loadPreset("2d-playground"); setTool("drag"); break;
        case "preset-stick": loadPreset("stick-figure"); break;
        case "preset-voxel": loadPreset("voxel-booleans"); break;
        case "preset-stack": showStackIslands(); break;
        case "tutorial": document.getElementById("btn-tutorial").click(); break;
        case "copy-schema":
          navigator.clipboard?.writeText(Editor.studioSchemaJson()).catch(() => {});
          showToast("Copied AI/software schema"); break;
      }
    });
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
  document.getElementById("btn-sample-stl").addEventListener("click", () => { pendingBinary = null; pendingName = "Wedge STL"; importFormat.value = "stl"; importText.value = Editor.sampleStl(); });
  document.getElementById("btn-sample-obj").addEventListener("click", () => { pendingBinary = null; pendingName = "Prism OBJ"; importFormat.value = "obj"; importText.value = Editor.sampleObj(); });
  document.getElementById("btn-sample-urdf").addEventListener("click", () => { pendingBinary = null; pendingName = "URDF Arm"; importFormat.value = "urdf"; importText.value = Editor.sampleUrdf(); });
  document.getElementById("btn-sample-usda").addEventListener("click", () => { pendingBinary = null; pendingName = "USDA Stage"; importFormat.value = "usda"; importText.value = Editor.sampleUsda(); });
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
    } catch (err) { showToast(`Drop failed: ${err.message || err}`); }
  });

  // --- Tutorial Dialog ---
  const tutorialDialog = document.getElementById("tutorial-dialog");
  function renderTutorial() {
    const step = TUTORIAL_STEPS[tutorialStep];
    document.getElementById("tutorial-progress").textContent = `Step ${tutorialStep + 1} of ${TUTORIAL_STEPS.length}`;
    document.getElementById("tutorial-title").textContent = step.title;
    document.getElementById("tutorial-body").textContent = step.body;
    const list = document.getElementById("tutorial-bullets");
    list.replaceChildren(...step.bullets.map((b) => el("li", { text: b })));
    document.getElementById("tutorial-try").textContent = step.actionLabel;
    document.getElementById("tutorial-prev").disabled = tutorialStep === 0;
    document.getElementById("tutorial-next").textContent = tutorialStep === TUTORIAL_STEPS.length - 1 ? "Done" : "Next";
  }
  document.getElementById("btn-tutorial").addEventListener("click", () => { tutorialStep = 0; renderTutorial(); tutorialDialog.showModal(); });
  document.getElementById("tutorial-close").addEventListener("click", () => tutorialDialog.close());
  document.getElementById("tutorial-prev").addEventListener("click", () => { if (tutorialStep > 0) { tutorialStep -= 1; renderTutorial(); } });
  document.getElementById("tutorial-next").addEventListener("click", () => { if (tutorialStep < TUTORIAL_STEPS.length - 1) { tutorialStep += 1; renderTutorial(); } else tutorialDialog.close(); });
  document.getElementById("tutorial-try").addEventListener("click", () => {
    TUTORIAL_STEPS[tutorialStep].action({ loadPreset, setTool, switchTab, showStackIslands, openOfflineRender });
    tutorialDialog.close();
  });

  // --- Topbar, Keyboard Shortcuts & Tree Controls ---
  document.addEventListener("keydown", (e) => {
    if (e.target.matches("input, textarea, select")) return;
    if (e.code === "Space") { e.preventDefault(); setPlaying(!playing); }
    else if (e.key === "r" || e.key === "R") { editor.reset(); updateHud(); showToast("Reset scene"); }
    else if (e.key === "Escape") closeMenus();
  });
  mode3dBtn.addEventListener("click", () => { editor.setMode("3d"); syncDoc(); renderAll(); });
  mode2dBtn.addEventListener("click", () => { editor.setMode("2d"); syncDoc(); renderAll(); });
  presetSelect.addEventListener("change", () => loadPreset(presetSelect.value));
  playBtn.addEventListener("click", () => setPlaying(!playing));
  document.getElementById("btn-step").addEventListener("click", () => { setPlaying(false); editor.step(doc.sim.dt || 1 / 60); updateHud(); });
  document.getElementById("btn-reset").addEventListener("click", () => { editor.reset(); updateHud(); showToast("Reset scene to start pose"); });
  document.getElementById("btn-export").addEventListener("click", exportSceneFile);
  document.getElementById("btn-share").addEventListener("click", async () => {
    const encoded = encodeShare(editor.exportJson());
    window.history.replaceState(null, "", `${window.location.pathname}?scene=${encoded}`);
    await navigator.clipboard?.writeText(window.location.href).catch(() => {});
    showToast("Share link copied to URL");
  });
  document.getElementById("btn-expand-all").addEventListener("click", () => { collapsedFolders.clear(); renderTree(); });
  document.getElementById("btn-collapse-all").addEventListener("click", () => {
    for (const key of ["cat-Environment", "cat-Lights & Cameras", "cat-Rigid Bodies", "cat-Models & Soft Tets", "cat-Fluids, Springs & Rods", "cat-Joints"]) {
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

  // --- Self-Describing Software / Future AI & MCP API ---
  window.DimensionStudio = {
    getSchema: () => JSON.parse(Editor.studioSchemaJson()),
    getState: () => JSON.parse(editor.exportJson()),
    getStats: () => JSON.parse(editor.statsJson()),
    getDebugOverlays: () => JSON.parse(editor.debugOverlaysJson()),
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
        case "tetrahedralize": editor.tetrahedralizeNode(cmd.id ?? selectedId, cmd.resolution ?? 5, Boolean(cmd.simulate_soft)); syncDoc(); renderAll(); break;
        case "convert_voxel_to_soft": editor.convertVoxelToSoft(cmd.id ?? selectedId, cmd.resolution ?? 4); viewport.invalidateMesh(cmd.id ?? selectedId); syncDoc(); renderAll(); break;
        case "set_robot_path": editor.setRobotWaypointsJson(JSON.stringify(cmd.waypoints || [])); syncDoc(); break;
        case "smooth_mesh": editor.smoothNode(cmd.id ?? selectedId, cmd.iterations ?? 2, cmd.lambda ?? 0.35); viewport.invalidateMesh(cmd.id ?? selectedId); syncDoc(); renderAll(); break;
        case "scale_mesh": editor.scaleNodeMesh(cmd.id ?? selectedId, cmd.factor ?? 1.0, Boolean(cmd.center)); viewport.invalidateMesh(cmd.id ?? selectedId); syncDoc(); renderAll(); break;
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
        case "render_offline": openOfflineRender(); break;
        case "play": setPlaying(true); break;
        case "pause": setPlaying(false); break;
        case "step": setPlaying(false); editor.step(doc.sim.dt || 1 / 60); updateHud(); break;
        case "reset": editor.reset(); updateHud(); break;
        default: throw new Error(`unknown command type: ${cmd.type}`);
      }
      return JSON.parse(editor.statsJson());
    },
  };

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
    if ((doc.render.show_contact_clusters || doc.render.show_islands) && now - lastOverlayTick > 90) {
      lastOverlayTick = now;
      cachedDebugOverlays = JSON.parse(editor.debugOverlaysJson());
    }
    viewport.render(editor, editor.bodyState(), doc.render, selectedId, {
      nodes: doc.nodes,
      waterParticles: editor.waterParticles(),
      springs: editor.springSegments(),
      softSurfaces: editor.softSurfaces(),
      tetEdges: (doc.render.show_tets || doc.render.algorithm === "tet-wireframe") ? editor.tetEdges() : null,
      robotPath: editor.robotPathPoints(),
      dragSegment: editor.dragSegment(),
      debugOverlays: cachedDebugOverlays,
    });
    updateHud();
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
}

main().catch((err) => {
  console.error("Studio failed to start:", err);
  const pre = document.createElement("pre");
  pre.style.cssText = "padding:2rem;color:#b91c1c;";
  pre.textContent = `Studio failed to start:\n${err}`;
  document.body.replaceChildren(pre);
});
