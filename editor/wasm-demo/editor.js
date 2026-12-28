// Dimension Studio Editor web client: connects the WASM Editor core to the scene tree,
// 2D/3D viewport, Cut tool, interactive weighted Graph tool, Water/Spring/Rod/Thin builders,
// tabbed Object/Physics/Render/Graph inspector, URDF/USDA/OBJ/STL importers, and ?scene= sharing.

import init, { Editor } from "./pkg/editor.js";
import { Viewport3D } from "./viewport3d.js";

const SWATCHES = ["#5b8def", "#ef6b73", "#52c4a0", "#f5a65b", "#9f7aea", "#38bdf8", "#f472b6", "#64748b"];

const PRESET_CAMERAS = {
  "friction-ramp": { yaw: 0.52, pitch: 0.36, distance: 8.8, target: [0.0, 1.15, 0.0] },
  "water-and-thin": { yaw: 0.42, pitch: 0.3, distance: 6.4, target: [0.1, 1.2, 0.0] },
  "springs-and-rods": { cx: 0.3, cy: 1.9, zoom: 88 },
  "graph-lab": { cx: 0.0, cy: 1.35, zoom: 86 },
  "box-stack": { yaw: 0.35, pitch: 0.28, distance: 8.6, target: [-0.4, 1.5, 0.0] },
  "robot-arm": { yaw: 0.65, pitch: 0.32, distance: 3.8, target: [0.2, 0.65, 0.0] },
  "usd-stage": { yaw: 0.55, pitch: 0.36, distance: 4.8, target: [0.0, 0.75, 0.0] },
  sandbox: { yaw: 0.52, pitch: 0.36, distance: 5.5, target: [0.0, 0.85, 0.0] },
};

const TOOL_TIPS = {
  select: "Click any object to inspect color, physics, or leave a note. Drag to orbit (3D) or pan (2D).",
  cut: "Drag a line across any Thin soft sheet, Spring coil, or Rod chain to slice it live!",
  graph: "Click empty space to place a vertex. Click two vertices in a row to add a weighted edge.",
};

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

function kindLabel(kind) {
  return kind?.type || "item";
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
    const input = el("input", { type: "number", step, value: Number(values[i] ?? 0).toFixed(2), "aria-label": `${label} ${axis}` });
    input.addEventListener("change", () => {
      const next = [...values];
      next[i] = Number.parseFloat(input.value) || 0;
      onChange(next);
    });
    return el("label", { class: "vec3-cell" }, axis, input);
  });
  return el("div", {}, el("p", { class: "section-label", text: label }), el("div", { class: "vec3-row" }, ...cells));
}

async function main() {
  await init();
  const editor = new Editor("friction-ramp");
  let doc = JSON.parse(editor.exportJson());
  let selectedId = doc.nodes.find((n) => n.kind?.type !== "ground")?.id ?? doc.nodes[0]?.id ?? null;
  let graphResult = JSON.parse(editor.solveGraphJson());
  let playing = true;
  let toastTimer = 0;

  const canvas = document.getElementById("viewport-canvas");
  const treeList = document.getElementById("scene-tree");
  const treeCount = document.getElementById("tree-count");
  const paneObject = document.getElementById("pane-object");
  const panePhysics = document.getElementById("pane-physics");
  const paneRender = document.getElementById("pane-render");
  const paneGraph = document.getElementById("pane-graph");
  const presetSelect = document.getElementById("preset-select");
  const playBtn = document.getElementById("btn-play");
  const mode3dBtn = document.getElementById("mode-3d");
  const mode2dBtn = document.getElementById("mode-2d");
  const commentText = document.getElementById("editor-comment-text");
  const hintEl = document.getElementById("viewport-hint");
  const toastEl = document.getElementById("toast");

  function setComment(text) {
    commentText.textContent = text;
  }

  function showToast(msg) {
    toastEl.textContent = msg;
    toastEl.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastEl.hidden = true; }, 2600);
  }

  function syncDoc() {
    doc = JSON.parse(editor.exportJson());
    viewport.mode = doc.mode || "3d";
    if (!doc.nodes.some((n) => n.id === selectedId)) {
      selectedId = doc.nodes.find((n) => n.kind?.type !== "ground")?.id ?? doc.nodes[0]?.id ?? null;
    }
    graphResult = JSON.parse(editor.solveGraphJson());
    const is2d = viewport.mode === "2d";
    mode2dBtn.classList.toggle("active", is2d);
    mode2dBtn.setAttribute("aria-pressed", String(is2d));
    mode3dBtn.classList.toggle("active", !is2d);
    mode3dBtn.setAttribute("aria-pressed", String(!is2d));
    document.getElementById("hud-mode").textContent = is2d ? "2D" : "3D";
  }

  const viewport = new Viewport3D(canvas, {
    onSelect: (id) => {
      selectedId = id;
      const node = doc.nodes.find((n) => n.id === id);
      if (node?.comment) setComment(`${node.name}: ${node.comment}`);
      renderTree();
      renderObjectInspector();
    },
    onCut: (origin, normal) => {
      const report = JSON.parse(editor.cutPlane(origin[0], origin[1], origin[2], normal[0], normal[1], normal[2]));
      showToast(report.message);
      setComment(report.message);
      updateHud();
    },
    onGraphClick: (wx, wy, hitVert) => {
      if (hitVert !== null) {
        if (viewport.selectedGraphVert === null) {
          viewport.selectedGraphVert = hitVert;
          setComment("Now click a second vertex to connect a weighted edge.");
        } else if (viewport.selectedGraphVert === hitVert) {
          viewport.selectedGraphVert = null;
        } else {
          const a = doc.graph.nodes.find((v) => v.id === viewport.selectedGraphVert);
          const b = doc.graph.nodes.find((v) => v.id === hitVert);
          const w = a && b ? Math.max(0.5, Math.hypot(a.x - b.x, a.y - b.y)) : 1.0;
          editor.addGraphEdge(viewport.selectedGraphVert, hitVert, Number(w.toFixed(1)));
          viewport.selectedGraphVert = null;
          syncDoc();
          renderGraphInspector();
          setComment(`Edge added (weight ${w.toFixed(1)}). ${graphResult.message}`);
        }
      } else {
        viewport.selectedGraphVert = null;
        editor.addGraphVertex(Number(wx.toFixed(2)), Number(wy.toFixed(2)));
        syncDoc();
        renderGraphInspector();
        setComment("Added vertex! Click two vertices to connect an edge.");
      }
    },
  });

  function setTool(name) {
    viewport.tool = name;
    viewport.selectedGraphVert = null;
    canvas.classList.toggle("tool-cut", name === "cut");
    canvas.classList.toggle("tool-graph", name === "graph");
    for (const btn of document.querySelectorAll("[data-tool]")) {
      const active = btn.dataset.tool === name;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }
    setComment(TOOL_TIPS[name] || TOOL_TIPS.select);
    hintEl.textContent = name === "cut"
      ? "Drag across a Thin sheet, Spring, or Rod to cut it!"
      : name === "graph"
        ? "Click empty space = new node · Click two nodes = weighted edge"
        : viewport.mode === "2d"
          ? "Drag to pan · Scroll to zoom · Click object to select"
          : "Drag to orbit · Shift+drag to pan · Scroll to zoom · Click to select";
  }

  // Hydrate shared link if ?scene=... or #scene=... is present.
  const params = new URLSearchParams(location.search);
  const hashScene = location.hash.startsWith("#scene=") ? location.hash.slice(7) : null;
  const shared = params.get("scene") || hashScene;
  if (shared) {
    try {
      editor.importJson(decodeShare(shared));
      syncDoc();
      showToast("Loaded shared scene");
    } catch (err) {
      console.error("Failed to load shared scene:", err);
      showToast("Could not decode shared link");
    }
  } else {
    syncDoc();
  }

  function updateHud() {
    const stats = JSON.parse(editor.statsJson());
    document.getElementById("hud-solver").textContent = stats.solver || doc.sim.solver;
    document.getElementById("hud-time").textContent = `${(stats.time ?? 0).toFixed(2)} s`;
    document.getElementById("hud-bodies").textContent = String(stats.body_count ?? 0);
    document.getElementById("hud-particles").textContent = String(stats.particle_count ?? 0);
    document.getElementById("hud-energy").textContent = `${(stats.energy ?? 0).toFixed(1)} J`;
  }

  function renderTree() {
    treeCount.textContent = String(doc.nodes.length);
    treeList.replaceChildren();
    const byParent = new Map();
    for (const node of doc.nodes) {
      const key = node.parent ?? 0;
      if (!byParent.has(key)) byParent.set(key, []);
      byParent.get(key).push(node);
    }
    const visit = (parentId, depth) => {
      for (const node of byParent.get(parentId) || []) {
        const row = el(
          "li",
          {
            class: `tree-row${node.id === selectedId ? " selected" : ""}${node.visible ? "" : " dimmed"}`,
            role: "treeitem",
            "aria-selected": node.id === selectedId ? "true" : "false",
            style: `padding-left:${0.42 + depth * 0.8}rem`,
            onclick: () => {
              selectedId = node.id;
              if (node.comment) setComment(`${node.name}: ${node.comment}`);
              renderTree();
              renderObjectInspector();
            },
          },
          el("span", { class: "tree-dot", style: `background:${node.color}` }),
          el("span", { class: "tree-name", text: node.name }),
          el("span", { class: "tree-tag", text: kindLabel(node.kind) }),
          el(
            "span",
            { class: "tree-actions" },
            el("button", {
              type: "button",
              class: "icon-btn",
              title: node.visible ? "Hide node" : "Show node",
              "aria-label": `${node.visible ? "Hide" : "Show"} ${node.name}`,
              text: node.visible ? "◉" : "○",
              onclick: (e) => {
                e.stopPropagation();
                node.visible = !node.visible;
                editor.updateNode(node.id, JSON.stringify(node));
                syncDoc();
                renderTree();
              },
            }),
            el("button", {
              type: "button",
              class: "icon-btn",
              title: "Delete node",
              "aria-label": `Delete ${node.name}`,
              text: "×",
              onclick: (e) => {
                e.stopPropagation();
                editor.deleteNode(node.id);
                viewport.invalidateMesh(node.id);
                syncDoc();
                renderTree();
                renderObjectInspector();
              },
            }),
          ),
        );
        treeList.append(row);
        visit(node.id, depth + 1);
      }
    };
    visit(0, 0);
  }

  function commitNode(node) {
    editor.updateNode(node.id, JSON.stringify(node));
    syncDoc();
    renderTree();
  }

  function renderObjectInspector() {
    paneObject.replaceChildren();
    const node = doc.nodes.find((n) => n.id === selectedId);
    if (!node) {
      paneObject.append(el("p", { class: "empty-state", text: "Select a node in the scene tree or click it in the viewport." }));
      return;
    }

    const nameInput = el("input", { type: "text", id: "obj-name", value: node.name, "aria-label": "Object name" });
    nameInput.addEventListener("change", () => { node.name = nameInput.value.trim() || node.name; commitNode(node); });
    paneObject.append(
      el("div", { class: "form-row" }, el("label", { for: "obj-name", text: "Name" }), nameInput),
      el("div", { class: "form-row" }, el("label", { text: "Shape" }), el("span", { class: "badge", text: kindLabel(node.kind) })),
    );

    const colorPicker = el("input", { type: "color", class: "color-input", id: "obj-color", value: node.color, "aria-label": "Object color" });
    colorPicker.addEventListener("input", () => { node.color = colorPicker.value; commitNode(node); });
    const swatchRow = el("div", { class: "swatches" }, colorPicker);
    for (const hex of SWATCHES) {
      swatchRow.append(el("button", {
        type: "button",
        class: `swatch${node.color.toLowerCase() === hex ? " active" : ""}`,
        style: `background:${hex}`,
        "aria-label": `Color ${hex}`,
        onclick: () => { node.color = hex; commitNode(node); renderObjectInspector(); },
      }));
    }
    paneObject.append(el("p", { class: "section-label", text: "Appearance" }), swatchRow);

    if (node.kind.type !== "group" && node.kind.type !== "ground") {
      paneObject.append(
        vec3Control("Position (m)", node.position, 0.1, (v) => { node.position = v; commitNode(node); }),
        vec3Control("Rotation (deg)", node.rotation_deg, 5, (v) => { node.rotation_deg = v; commitNode(node); }),
      );
    }

    if (node.kind.type === "box") {
      paneObject.append(vec3Control("Half size (m)", node.kind.half, 0.05, (v) => { node.kind.half = v.map((x) => Math.max(0.05, x)); commitNode(node); }));
    } else if (node.kind.type === "sphere") {
      paneObject.append(sliderControl({ label: "Radius (m)", value: node.kind.radius, min: 0.1, max: 2.0, step: 0.05, onInput: (v) => { node.kind.radius = v; commitNode(node); } }));
    } else if (node.kind.type === "water") {
      paneObject.append(
        sliderControl({ label: "Spacing (m)", value: node.kind.spacing, min: 0.12, max: 0.36, step: 0.02, onInput: (v) => { node.kind.spacing = v; commitNode(node); } }),
        sliderControl({ label: "Density (kg/m³)", value: node.kind.density, min: 200, max: 2000, step: 50, format: (v) => String(Math.round(v)), onInput: (v) => { node.kind.density = v; commitNode(node); } }),
      );
    } else if (node.kind.type === "spring") {
      paneObject.append(
        sliderControl({ label: "Stiffness (N/m)", value: node.kind.stiffness, min: 5, max: 180, step: 1, format: (v) => String(Math.round(v)), onInput: (v) => { node.kind.stiffness = v; commitNode(node); } }),
        sliderControl({ label: "Damping", value: node.kind.damping, min: 0, max: 8, step: 0.2, onInput: (v) => { node.kind.damping = v; commitNode(node); } }),
        sliderControl({ label: "Rest length (m)", value: node.kind.rest_length, min: 0.5, max: 3.5, step: 0.1, onInput: (v) => { node.kind.rest_length = v; commitNode(node); } }),
      );
    } else if (node.kind.type === "rod") {
      paneObject.append(
        sliderControl({ label: "Segments", value: node.kind.segments, min: 2, max: 10, step: 1, format: (v) => String(Math.round(v)), onInput: (v) => { node.kind.segments = Math.round(v); commitNode(node); } }),
        sliderControl({ label: "Length (m)", value: node.kind.length, min: 0.8, max: 4.5, step: 0.1, onInput: (v) => { node.kind.length = v; commitNode(node); } }),
      );
    } else if (node.kind.type === "thin") {
      paneObject.append(
        sliderControl({ label: "Young (kPa)", value: node.kind.young / 1000, min: 4, max: 120, step: 2, format: (v) => `${Math.round(v)}`, onInput: (v) => { node.kind.young = v * 1000; commitNode(node); } }),
        sliderControl({ label: "Columns", value: node.kind.cols, min: 2, max: 8, step: 1, format: (v) => String(Math.round(v)), onInput: (v) => { node.kind.cols = Math.round(v); commitNode(node); } }),
      );
    }

    const noteInput = el("textarea", { class: "note-box", id: "obj-comment", placeholder: "Leave a friendly note about this object..." });
    noteInput.value = node.comment || "";
    noteInput.addEventListener("change", () => { node.comment = noteInput.value; setComment(node.comment || TOOL_TIPS[viewport.tool]); commitNode(node); });

    paneObject.append(el("p", { class: "section-label", text: "Note / Comment" }), noteInput);

    paneObject.append(el("p", { class: "section-label", text: "Physics Material" }));
    const dynCheck = el("input", { type: "checkbox", id: "obj-dynamic", checked: node.physics.dynamic });
    dynCheck.addEventListener("change", () => { node.physics.dynamic = dynCheck.checked; commitNode(node); });
    paneObject.append(
      el("label", { class: "check-row" }, el("span", { text: "Dynamic body" }), dynCheck),
      sliderControl({ label: "Mass (kg)", value: node.physics.mass, min: 0.1, max: 25, step: 0.1, onInput: (v) => { node.physics.mass = v; commitNode(node); } }),
      sliderControl({ label: "Friction (μ)", value: node.physics.friction, min: 0, max: 1.5, step: 0.02, onInput: (v) => { node.physics.friction = v; commitNode(node); } }),
      sliderControl({ label: "Restitution (bounce)", value: node.physics.restitution, min: 0, max: 1.0, step: 0.02, onInput: (v) => { node.physics.restitution = v; commitNode(node); } }),
      el("div", { class: "tool-group", style: "margin-top:0.3rem" },
        el("button", {
          type: "button", class: "btn", text: "Duplicate",
          onclick: () => {
            const copyId = editor.duplicateNode(node.id);
            if (copyId) { selectedId = copyId; syncDoc(); renderTree(); renderObjectInspector(); }
          },
        }),
        el("button", {
          type: "button", class: "btn btn-danger", text: "Delete",
          onclick: () => {
            editor.deleteNode(node.id); viewport.invalidateMesh(node.id); syncDoc(); renderTree(); renderObjectInspector();
          },
        }),
      ),
    );
  }

  function renderPhysicsInspector() {
    panePhysics.replaceChildren();
    const sim = doc.sim;
    const apply = () => editor.updateSim(JSON.stringify(sim));

    const solverSel = el("select", { id: "sim-solver", "aria-label": "Rigid solver" },
      el("option", { value: "soft-step", text: "SoftStep (Box2D v3)" }),
      el("option", { value: "xpbd", text: "XPBD" }),
      el("option", { value: "avbd", text: "AVBD" }),
    );
    solverSel.value = sim.solver;
    solverSel.addEventListener("change", () => { sim.solver = solverSel.value; apply(); updateHud(); });

    const softSel = el("select", { id: "sim-soft-solver", "aria-label": "Soft solver" },
      el("option", { value: "vbd", text: "VBD" }),
      el("option", { value: "xpbd", text: "XPBD" }),
      el("option", { value: "neural", text: "Neural (NeDO)" }),
    );
    softSel.value = sim.soft_solver;
    softSel.addEventListener("change", () => { sim.soft_solver = softSel.value; apply(); });

    const gravChips = el("div", { class: "chip-row" },
      ...[["Earth", -9.81], ["Moon", -1.62], ["Zero-G", 0]].map(([label, g]) =>
        el("button", { type: "button", class: "chip-btn", text: label, onclick: () => { sim.gravity[1] = g; apply(); renderPhysicsInspector(); } }),
      ),
    );
    const sleepCheck = el("input", { type: "checkbox", checked: sim.sleeping });
    sleepCheck.addEventListener("change", () => { sim.sleeping = sleepCheck.checked; apply(); });

    panePhysics.append(
      el("p", { class: "section-label", text: "Solvers" }),
      el("div", { class: "form-row" }, el("label", { for: "sim-solver", text: "Rigid solver" }), solverSel),
      el("div", { class: "form-row" }, el("label", { for: "sim-soft-solver", text: "Soft solver" }), softSel),
      el("p", { class: "section-label", text: "World" }),
      gravChips,
      sliderControl({ label: "Gravity Y (m/s²)", value: sim.gravity[1], min: -20, max: 5, step: 0.1, onInput: (v) => { sim.gravity[1] = v; apply(); } }),
      sliderControl({ label: "Substeps", value: sim.substeps, min: 1, max: 16, step: 1, format: (v) => String(Math.round(v)), onInput: (v) => { sim.substeps = Math.round(v); apply(); } }),
      sliderControl({ label: "Iterations", value: sim.iterations, min: 1, max: 16, step: 1, format: (v) => String(Math.round(v)), onInput: (v) => { sim.iterations = Math.round(v); apply(); } }),
      sliderControl({ label: "Global friction (μ)", value: sim.global_friction, min: 0, max: 1.5, step: 0.02, onInput: (v) => { sim.global_friction = v; apply(); } }),
      sliderControl({ label: "Rolling friction", value: sim.rolling_friction, min: 0, max: 0.4, step: 0.01, onInput: (v) => { sim.rolling_friction = v; apply(); } }),
      sliderControl({ label: "Damping", value: sim.damping, min: 0, max: 0.4, step: 0.01, onInput: (v) => { sim.damping = v; apply(); } }),
      el("label", { class: "check-row" }, el("span", { text: "Allow sleeping" }), sleepCheck),
    );
  }

  function renderRenderInspector() {
    paneRender.replaceChildren();
    const r = doc.render;
    const apply = () => editor.updateRender(JSON.stringify(r));

    const algoSel = el("select", { id: "render-algo", "aria-label": "Render algorithm" },
      el("option", { value: "shaded", text: "Shaded (Hemisphere + Sun)" }),
      el("option", { value: "flat", text: "Flat directional" }),
      el("option", { value: "wireframe", text: "Wireframe" }),
      el("option", { value: "normals", text: "Surface normals" }),
      el("option", { value: "contacts", text: "Activity & velocities" }),
    );
    algoSel.value = r.algorithm;
    algoSel.addEventListener("change", () => { r.algorithm = algoSel.value; apply(); });

    const toggle = (label, key) => {
      const cb = el("input", { type: "checkbox", checked: Boolean(r[key]) });
      cb.addEventListener("change", () => { r[key] = cb.checked; apply(); });
      return el("label", { class: "check-row" }, el("span", { text: label }), cb);
    };
    const bgInput = el("input", { type: "color", class: "color-input", value: r.background || "#eef3f9", "aria-label": "Background tint" });
    bgInput.addEventListener("input", () => { r.background = bgInput.value; apply(); });

    paneRender.append(
      el("p", { class: "section-label", text: "Shading Algorithm" }),
      el("div", { class: "form-row" }, el("label", { for: "render-algo", text: "Mode" }), algoSel),
      el("div", { class: "form-row" }, el("label", { text: "Background" }), bgInput),
      el("p", { class: "section-label", text: "Overlays" }),
      toggle("Show ground grid", "show_grid"),
      toggle("Show world axes", "show_axes"),
      toggle("Project shadows", "show_shadows"),
      toggle("Show velocity arrows", "show_velocities"),
      el("p", { class: "section-label", text: "Lighting" }),
      sliderControl({ label: "Sun azimuth (°)", value: r.light_azimuth_deg, min: -180, max: 180, step: 2, format: (v) => `${Math.round(v)}°`, onInput: (v) => { r.light_azimuth_deg = v; apply(); } }),
      sliderControl({ label: "Sun elevation (°)", value: r.light_elevation_deg, min: 10, max: 85, step: 1, format: (v) => `${Math.round(v)}°`, onInput: (v) => { r.light_elevation_deg = v; apply(); } }),
      sliderControl({ label: "Ambient fill", value: r.ambient, min: 0.05, max: 0.85, step: 0.02, onInput: (v) => { r.ambient = v; apply(); } }),
    );
  }

  function renderGraphInspector() {
    paneGraph.replaceChildren();
    const g = doc.graph;
    const apply = () => {
      editor.updateGraph(JSON.stringify(g));
      syncDoc();
      renderGraphInspector();
    };

    const algoSel = el("select", { id: "graph-algo", "aria-label": "Graph algorithm" },
      el("option", { value: "dijkstra", text: "Dijkstra (shortest weight)" }),
      el("option", { value: "bfs", text: "BFS (fewest hops)" }),
      el("option", { value: "prim", text: "Prim MST (spanning tree)" }),
    );
    algoSel.value = g.algo;
    algoSel.addEventListener("change", () => { g.algo = algoSel.value; apply(); });

    const vertexSelect = (label, key) => {
      const sel = el("select", { "aria-label": label },
        ...g.nodes.map((v) => el("option", { value: String(v.id), text: `${v.label} (#${v.id})` })),
      );
      sel.value = String(g[key]);
      sel.addEventListener("change", () => { g[key] = Number(sel.value); apply(); });
      return el("div", { class: "form-row" }, el("label", { text: label }), sel);
    };

    paneGraph.append(
      el("p", { class: "section-label", text: "Graph Algorithm" }),
      el("div", { class: "form-row" }, el("label", { for: "graph-algo", text: "Solver" }), algoSel),
      el("div", { class: "chip-row" },
        el("button", { type: "button", class: "btn btn-primary", text: "Sample graph", onclick: () => { editor.loadSampleGraph(); syncDoc(); setTool("graph"); renderGraphInspector(); } }),
        el("button", { type: "button", class: "btn", text: "Clear graph", onclick: () => { g.nodes = []; g.edges = []; apply(); } }),
      ),
      el("p", { class: "empty-state", text: graphResult.message }),
      ...(g.nodes.length ? [vertexSelect("Start", "start"), vertexSelect("Goal", "goal")] : []),
      el("p", { class: "section-label", text: `Vertices (${g.nodes.length}) · Edges (${g.edges.length})` }),
    );
  }

  function refreshAll() {
    renderTree();
    renderObjectInspector();
    renderPhysicsInspector();
    renderRenderInspector();
    renderGraphInspector();
    updateHud();
  }

  // Tab switching
  const tabs = [
    [document.getElementById("tab-object"), paneObject],
    [document.getElementById("tab-physics"), panePhysics],
    [document.getElementById("tab-render"), paneRender],
    [document.getElementById("tab-graph"), paneGraph],
  ];
  function activateTab(targetBtn) {
    for (const [b, p] of tabs) {
      const active = b === targetBtn;
      b.classList.toggle("active", active);
      b.setAttribute("aria-selected", active ? "true" : "false");
      p.hidden = !active;
    }
  }
  for (const [btn] of tabs) btn.addEventListener("click", () => activateTab(btn));

  // Mode toggle (3D / 2D)
  mode3dBtn.addEventListener("click", () => {
    editor.setMode("3d");
    syncDoc();
    setTool(viewport.tool);
    refreshAll();
  });
  mode2dBtn.addEventListener("click", () => {
    editor.setMode("2d");
    syncDoc();
    setTool(viewport.tool);
    refreshAll();
  });

  // Viewport tool buttons
  for (const btn of document.querySelectorAll("[data-tool]")) {
    btn.addEventListener("click", () => {
      setTool(btn.dataset.tool);
      if (btn.dataset.tool === "graph") activateTab(document.getElementById("tab-graph"));
    });
  }

  // Quick-add buttons
  for (const btn of document.querySelectorAll("[data-add]")) {
    btn.addEventListener("click", () => {
      const kind = btn.dataset.add;
      const newId = editor.addNode(kind);
      if (kind === "graph") {
        syncDoc();
        setTool("graph");
        activateTab(document.getElementById("tab-graph"));
        renderGraphInspector();
        showToast("Graph loaded! Click nodes to connect.");
        return;
      }
      selectedId = newId;
      syncDoc();
      renderTree();
      renderObjectInspector();
      const added = doc.nodes.find((n) => n.id === newId);
      if (added?.comment) setComment(`${added.name}: ${added.comment}`);
    });
  }

  // Top toolbar actions
  presetSelect.addEventListener("change", () => {
    editor.loadPreset(presetSelect.value);
    const cam = PRESET_CAMERAS[presetSelect.value];
    syncDoc();
    if (cam) {
      if (doc.mode === "2d") viewport.ortho = { cx: cam.cx ?? 0, cy: cam.cy ?? 1.5, zoom: cam.zoom ?? 82 };
      else viewport.camera = { yaw: cam.yaw, pitch: cam.pitch, distance: cam.distance, target: [...cam.target] };
    }
    if (presetSelect.value === "graph-lab") { setTool("graph"); activateTab(document.getElementById("tab-graph")); }
    else if (presetSelect.value === "springs-and-rods") { setTool("cut"); }
    else { setTool("select"); }
    refreshAll();
  });
  playBtn.addEventListener("click", () => {
    playing = !playing;
    playBtn.textContent = playing ? "Pause" : "Play";
    playBtn.setAttribute("aria-pressed", playing ? "true" : "false");
  });
  document.getElementById("btn-step").addEventListener("click", () => { editor.step(doc.sim.dt); updateHud(); });
  document.getElementById("btn-reset").addEventListener("click", () => { editor.reset(); updateHud(); showToast("Scene reset"); });
  document.getElementById("btn-share").addEventListener("click", async () => {
    const encoded = encodeShare(editor.exportJson());
    const url = new URL(location.href);
    url.searchParams.set("scene", encoded);
    url.hash = "";
    history.replaceState(null, "", url.toString());
    try { await navigator.clipboard.writeText(url.toString()); showToast("Share link copied!"); }
    catch { showToast("Link updated in address bar"); }
  });

  // Import dialog
  const dialog = document.getElementById("import-dialog");
  const importFormat = document.getElementById("import-format");
  const importText = document.getElementById("import-text");
  const importStatus = document.getElementById("import-status");
  const importFile = document.getElementById("import-file");
  let pendingBytes = null;
  let pendingName = "Imported Asset";

  document.getElementById("btn-import").addEventListener("click", () => {
    importStatus.textContent = "";
    importStatus.classList.remove("error");
    dialog.showModal();
  });
  document.getElementById("import-close").addEventListener("click", () => dialog.close());
  document.getElementById("import-cancel").addEventListener("click", () => dialog.close());
  document.getElementById("btn-sample-urdf").addEventListener("click", () => {
    importFormat.value = "urdf"; importText.value = Editor.sampleUrdf(); pendingBytes = null; importStatus.textContent = "Sample URDF ready.";
  });
  document.getElementById("btn-sample-usda").addEventListener("click", () => {
    importFormat.value = "usda"; importText.value = Editor.sampleUsda(); pendingBytes = null; importStatus.textContent = "Sample USDA ready.";
  });
  importFile.addEventListener("change", async () => {
    const file = importFile.files?.[0];
    if (!file) return;
    pendingName = file.name.replace(/\.[^.]+$/, "");
    const ext = (file.name.split(".").pop() || "").toLowerCase();
    if (ext === "stl") {
      importFormat.value = "stl";
      pendingBytes = new Uint8Array(await file.arrayBuffer());
      importText.value = `[STL loaded: ${file.name} (${pendingBytes.length} bytes)]`;
    } else {
      pendingBytes = null;
      importText.value = await file.text();
      if (ext === "urdf" || ext === "xml") importFormat.value = "urdf";
      else if (ext === "usda" || ext === "usd") importFormat.value = "usda";
      else if (ext === "obj") importFormat.value = "obj";
      else if (ext === "json") importFormat.value = "json";
    }
    importStatus.textContent = `Loaded ${file.name}.`;
  });
  document.getElementById("import-apply").addEventListener("click", () => {
    try {
      const fmt = importFormat.value;
      const text = importText.value.trim();
      let report = null;
      if (fmt === "urdf") report = JSON.parse(editor.importUrdf(text));
      else if (fmt === "usda") report = JSON.parse(editor.importUsda(text));
      else if (fmt === "obj") report = JSON.parse(editor.importObj(text, pendingName));
      else if (fmt === "stl") report = JSON.parse(editor.importStl(pendingBytes || new TextEncoder().encode(text), pendingName));
      else editor.importJson(text);
      if (report?.root_id) selectedId = report.root_id;
      syncDoc();
      refreshAll();
      dialog.close();
      showToast(report ? `Imported ${report.added_nodes} node(s)` : "Scene JSON loaded");
    } catch (err) {
      importStatus.textContent = String(err.message ?? err);
      importStatus.classList.add("error");
    }
  });

  refreshAll();
  let last = performance.now();
  let frameCount = 0;
  function tick(now) {
    const dt = Math.min((now - last) / 1000, 0.05);
    last = now;
    if (playing && dt > 0) editor.step(doc.sim.dt);
    viewport.render(editor, editor.bodyState(), doc.render, selectedId, {
      waterParticles: editor.waterParticles(),
      springSegments: editor.springSegments(),
      softSurfaces: editor.softSurfaces(),
      graph: doc.graph,
      graphResult,
    });
    if ((frameCount++ % 6) === 0) updateHud();
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);
  document.documentElement.dataset.ready = "true";
}

main().catch((err) => {
  console.error(err);
  const note = document.createElement("p");
  note.className = "failure";
  note.textContent = `Editor failed to start: ${err.message ?? err}. Build it with "just build-editor-wasm".`;
  document.body.append(note);
});
