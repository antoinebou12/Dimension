// Dimension Studio standalone SPA coordinator.
// Renderer backends live under ./renderer/ and UI panels live under ./ui/.

import init, { Editor } from "./pkg/editor.js";
import { Viewport3D } from "./viewport3d.js";
import { decodeShare, downloadText, el, encodeShare, iconStroke, svgIcon } from "./ui/dom.js";
import {
  TEXTURE_KINDS,
  renderModelInspector,
  renderObjectInspector,
  renderPhysicsInspector,
  renderRenderInspector,
} from "./ui/inspectors.js";
import { bindTutorialDialog } from "./ui/tutorial.js";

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

const FOLDER_META = {
  Environment: { glyph: "E", color: "#64748b" },
  "Lights & Cameras": { glyph: "L", color: "#0891b2" },
  "Rigid Bodies": { glyph: "R", color: "#4f46e5" },
  "Models & Soft Tets": { glyph: "M", color: "#db2777" },
  "Fluids, Springs & Rods": { glyph: "F", color: "#0d9488" },
};

const SHORT_KIND = {
  ground: "gnd", group: "grp", box: "box", sphere: "sph", capsule: "cap", cylinder: "cyl",
  mesh: "mesh", water: "h2o", spring: "spr", rod: "rod", thin: "thin",
  light: "lgt", camera: "cam", stickfigure: "rig", voxelcsg: "csg",
};

function categoryForNode(node) {
  const t = node.kind?.type;
  if (t === "ground" || node.role === "ramp" || node.role === "environment") return "Environment";
  if (t === "light" || t === "camera") return "Lights & Cameras";
  if (t === "mesh" || t === "thin" || t === "voxelcsg") return "Models & Soft Tets";
  if (t === "water" || t === "spring" || t === "rod") return "Fluids, Springs & Rods";
  return "Rigid Bodies";
}

async function main() {
  await init();
  const editor = new Editor("friction-ramp");
  let doc = JSON.parse(editor.exportJson());
  let selectedId = doc.nodes.find((n) => n.kind?.type !== "ground")?.id ?? doc.nodes[0]?.id ?? null;
  let playing = true;
  let toastTimer = 0;
  let lastOverlayTick = 0;
  let cachedDebugOverlays = null;
  const modelState = { tetResolution: 5, smoothIters: 2, scaleFactor: 1.15 };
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
    viewport.syncProceduralTexture(texKind, Editor.proceduralTextureRgba(texKind, 64), Editor.proceduralBumpRgba(texKind, 64), 64);
  }

  const viewport = new Viewport3D(canvas, webgpuCanvas, overlay, {
    onSelect: (id) => {
      selectedId = id;
      const node = doc.nodes.find((n) => n.id === id);
      if (node?.comment) setTip(`${node.name}: ${node.comment}`);
      if (node?.texture) applyProceduralTexture(node.texture);
      renderTree();
      renderObjectInspector(paneObject, inspectorCtx);
      renderModelInspector(paneModel, inspectorCtx);
    },
    onCut: (origin, normal) => {
      const report = JSON.parse(editor.cutPlane(origin[0], origin[1], origin[2], normal[0], normal[1], normal[2]));
      showToast(report.message); setTip(report.message); updateHud();
    },
    onDragStart: (x, y) => {
      const hit = editor.beginDrag2d(x, y);
      if (hit) { selectedId = hit; renderTree(); return true; }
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
      const active = tab === name;
      const btn = document.getElementById(`tab-${tab}`);
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-selected", String(active));
      document.getElementById(`pane-${tab}`).hidden = !active;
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
    if (viewport.backendPreference !== "auto" && doc.render.backend === "auto") {
      doc.render.backend = viewport.backendPreference;
      editor.updateRender(JSON.stringify(doc.render));
    }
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
    if (current) updateNode(fn(current));
  }

  function buildNodeItem(node, childrenByParent) {
    const children = childrenByParent.get(node.id) || [];
    const key = `node-${node.id}`;
    const hasKids = children.length > 0;
    const isCollapsed = collapsedFolders.has(key);
    const kindType = node.kind?.type || "item";
    const tetCount = kindType === "mesh" ? (node.kind.tets?.length || 0) : 0;
    const badge = tetCount > 0 ? `${tetCount}t` : (SHORT_KIND[kindType] || kindType);

    const toggle = hasKids
      ? el("button", {
          type: "button", class: "tree-toggle",
          "aria-label": isCollapsed ? `Expand ${node.name}` : `Collapse ${node.name}`,
          text: isCollapsed ? "▸" : "▾",
          onclick: (e) => {
            e.stopPropagation();
            if (isCollapsed) collapsedFolders.delete(key); else collapsedFolders.add(key);
            renderTree();
          },
        })
      : el("span", { class: "tree-toggle spacer", text: "" });

    const row = el("div", {
      class: `tree-row${node.id === selectedId ? " selected" : ""}`,
      onclick: () => {
        selectedId = node.id;
        if (node.comment) setTip(`${node.name}: ${node.comment}`);
        if (node.texture) applyProceduralTexture(node.texture);
        renderTree();
        renderObjectInspector(paneObject, inspectorCtx);
        renderModelInspector(paneModel, inspectorCtx);
      },
    },
      toggle,
      svgIcon(kindType, iconStroke(kindType, node.color)),
      el("span", { class: "tree-swatch", style: `background:${node.color}` }),
      el("span", { class: "tree-label", text: node.name }),
      el("span", { class: `tree-meta${(node.kind?.simulate_soft || kindType === "thin") ? " soft" : ""}`, text: badge }),
      el("button", {
        type: "button", class: `tree-eye${node.visible ? "" : " off"}`,
        "aria-label": node.visible ? `Hide ${node.name}` : `Show ${node.name}`,
        text: node.visible ? "●" : "○",
        onclick: (e) => { e.stopPropagation(); updateNode({ ...node, visible: !node.visible }); },
      }),
    );

    const li = el("li", {
      class: "tree-item", role: "treeitem",
      "aria-selected": String(node.id === selectedId),
      "aria-expanded": hasKids ? String(!isCollapsed) : null,
    }, row);
    if (hasKids && !isCollapsed) {
      li.append(el("ul", { class: "tree-children", role: "group" }, ...children.map((c) => buildNodeItem(c, childrenByParent))));
    }
    return li;
  }

  function buildFolder(key, label, glyph, glyphColor, childElements) {
    const isCollapsed = collapsedFolders.has(key);
    const toggle = el("button", {
      type: "button", class: "tree-toggle",
      "aria-label": isCollapsed ? `Expand ${label}` : `Collapse ${label}`,
      text: isCollapsed ? "▸" : "▾",
      onclick: (e) => {
        e.stopPropagation();
        if (isCollapsed) collapsedFolders.delete(key); else collapsedFolders.add(key);
        renderTree();
      },
    });
    const row = el("div", {
      class: "tree-row folder",
      onclick: () => { if (isCollapsed) collapsedFolders.delete(key); else collapsedFolders.add(key); renderTree(); },
    },
      toggle,
      el("span", { class: "tree-glyph", style: `background:${glyphColor}`, text: glyph }),
      el("span", { class: "tree-label", text: label }),
      el("span", { class: "tree-meta", text: String(childElements.length) }),
    );
    const li = el("li", { class: "tree-item", role: "treeitem", "aria-expanded": String(!isCollapsed) }, row);
    if (!isCollapsed && childElements.length) li.append(el("ul", { class: "tree-children", role: "group" }, ...childElements));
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
        list.push(node); childrenByParent.set(node.parent, list);
      } else roots.push(node);
    }
    const buckets = new Map(Object.keys(FOLDER_META).map((k) => [k, []]));
    for (const node of roots) buckets.get(categoryForNode(node)).push(buildNodeItem(node, childrenByParent));
    const topFolders = [];
    for (const [cat, items] of buckets.entries()) {
      if (items.length) topFolders.push(buildFolder(`cat-${cat}`, cat, FOLDER_META[cat].glyph, FOLDER_META[cat].color, items));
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

  function exportSceneFile() {
    const slug = (doc.name || "scene").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "scene";
    downloadText(`${slug}.dimension.json`, editor.exportPrettyJson());
    showToast(`Exported ${slug}.dimension.json`);
  }

  function showStackIslands() {
    loadPreset("box-stack");
    editor.updateRender(JSON.stringify({ ...doc.render, show_contact_clusters: true, show_islands: true }));
    syncDoc(); switchTab("render"); renderRenderInspector(paneRender, inspectorCtx);
  }

  // Offline Mist Render Dialog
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
    offlineCanvas.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(rgba), w, h), 0, 0);
    offlineStatus.textContent = `Rendered ${w} x ${h} at ${spp} spp in ${Math.round(performance.now() - t0)} ms (mist=${mistVal.toFixed(2)})`;
  }

  function openOfflineRender() {
    offlineMist.value = String(doc.render.mist_density ?? 0.045);
    offlineDialog.showModal();
    runOfflineMistRender();
  }

  // Import Dialog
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

  const inspectorCtx = {
    getDoc: () => doc,
    getSelectedId: () => selectedId,
    getModelState: () => modelState,
    patchNode,
    applyProceduralTexture,
    setTool,
    openImportDialog,
    openOfflineRender,
    exportSceneFile,
    exportPrettyJson: () => editor.exportPrettyJson(),
    copySchema: async () => {
      await navigator.clipboard?.writeText(Editor.studioSchemaJson()).catch(() => {});
      showToast("Copied AI/software schema manifest");
    },
    lookThroughCamera: (node) => {
      const k = node.kind;
      const dx = node.position[0] - k.target[0];
      const dy = node.position[1] - k.target[1];
      const dz = node.position[2] - k.target[2];
      const dist = Math.max(1.8, Math.hypot(dx, dy, dz));
      viewport.camera = { target: [...k.target], distance: dist, yaw: Math.atan2(dx, dz), pitch: Math.max(-1.2, Math.min(1.2, Math.asin(dy / dist))) };
      showToast(`Viewing through ${node.name}`);
    },
    convertVoxelToSoft: (id) => {
      try {
        const res = JSON.parse(editor.convertVoxelToSoft(id, 4));
        viewport.invalidateMesh(id); syncDoc(); renderAll();
        showToast(`Converted to ${res.tet_count} soft tetrahedra`);
      } catch (err) { showToast(String(err)); }
    },
    loadPresetRobotArc: () => {
      editor.setRobotWaypointsJson(JSON.stringify([[0.85, 0.95, 0.0], [0.62, 1.48, 0.25], [0.18, 1.32, 0.45], [0.72, 0.72, -0.25]]));
      syncDoc(); showToast("Loaded arc waypoint path");
    },
    clearRobotWaypoints: () => { editor.clearRobotWaypoints(); syncDoc(); showToast("Cleared robot waypoints"); },
    duplicateNode: (id) => { const copy = editor.duplicateNode(id); if (copy) selectedId = copy; syncDoc(); renderAll(); },
    deleteNode: (id) => { editor.deleteNode(id); syncDoc(); renderAll(); },
    addBuiltinModel: (id, label) => {
      try {
        selectedId = editor.addBuiltinModel(id); viewport.meshCache.clear(); syncDoc(); renderAll();
        showToast(`Added ${label} mesh`);
      } catch (err) { showToast(String(err)); }
    },
    loadSampleStl: () => {
      const rep = JSON.parse(editor.importStl(new TextEncoder().encode(Editor.sampleStl()), "Sample Wedge STL"));
      selectedId = rep.root_id; viewport.meshCache.clear(); syncDoc(); renderAll();
      showToast("Loaded sample STL wedge");
    },
    getMeshStats: (id) => { const text = editor.nodeMeshStatsJson(id); return text ? JSON.parse(text) : null; },
    scaleNodeMesh: (id, factor) => {
      editor.scaleNodeMesh(id, factor, true); viewport.invalidateMesh(id); syncDoc();
      renderModelInspector(paneModel, inspectorCtx);
    },
    smoothNode: (id, iters) => {
      editor.smoothNode(id, iters, 0.35); viewport.invalidateMesh(id); syncDoc();
      renderModelInspector(paneModel, inspectorCtx);
    },
    tetrahedralizeNode: (id, res, simulateSoft) => {
      try {
        const out = JSON.parse(editor.tetrahedralizeNode(id, res, simulateSoft));
        viewport.invalidateMesh(id); syncDoc(); renderTree();
        renderModelInspector(paneModel, inspectorCtx); updateHud();
        showToast(`Generated ${out.tet_count} tetrahedra (q=${out.mean_tet_quality.toFixed(2)})`);
      } catch (err) { showToast(String(err)); }
    },
    saveSim: (patch) => { editor.updateSim(JSON.stringify({ ...doc.sim, ...patch })); syncDoc(); updateHud(); },
    saveRender: (patch) => { editor.updateRender(JSON.stringify({ ...doc.render, ...patch })); syncDoc(); },
    setBackend: (pref) => {
      editor.updateRender(JSON.stringify({ ...doc.render, backend: pref }));
      syncDoc();
      viewport.setBackendPreference(pref).catch(() => {});
    },
  };

  function renderAll() {
    renderTree();
    renderObjectInspector(paneObject, inspectorCtx);
    renderModelInspector(paneModel, inspectorCtx);
    renderPhysicsInspector(panePhysics, inspectorCtx);
    renderRenderInspector(paneRender, inspectorCtx);
    updateHud();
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
    viewport.meshCache.clear(); syncDoc(); renderAll(); showToast(message); setTip(message);
  }

  // Menu bar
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
      if (!wasOpen) { target.hidden = false; trig.setAttribute("aria-expanded", "true"); }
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
        case "duplicate": if (selectedId) inspectorCtx.duplicateNode(selectedId); break;
        case "delete": if (selectedId) inspectorCtx.deleteNode(selectedId); break;
        case "reset-sim": editor.reset(); updateHud(); showToast("Reset simulation"); break;
        case "toggle-clusters": inspectorCtx.saveRender({ show_contact_clusters: !doc.render.show_contact_clusters }); renderRenderInspector(paneRender, inspectorCtx); break;
        case "toggle-islands": inspectorCtx.saveRender({ show_islands: !doc.render.show_islands }); renderRenderInspector(paneRender, inspectorCtx); break;
        case "toggle-tets": inspectorCtx.saveRender({ show_tets: !doc.render.show_tets }); renderRenderInspector(paneRender, inspectorCtx); break;
        case "toggle-backend": inspectorCtx.setBackend(viewport.backendName === "WebGPU" ? "webgl2" : "webgpu"); renderRenderInspector(paneRender, inspectorCtx); break;
        case "preset-robot": loadPreset("robot-arm"); break;
        case "preset-2d": loadPreset("2d-playground"); setTool("drag"); break;
        case "preset-stick": loadPreset("stick-figure"); break;
        case "preset-voxel": loadPreset("voxel-booleans"); break;
        case "preset-stack": showStackIslands(); break;
        case "tutorial": document.getElementById("btn-tutorial").click(); break;
        case "copy-schema": inspectorCtx.copySchema(); break;
      }
    });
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
      importFormat.value = lower.endsWith(".obj") ? "obj" : (lower.endsWith(".urdf") || lower.endsWith(".xml")) ? "urdf" : (lower.endsWith(".usda") || lower.endsWith(".usd")) ? "usda" : "json";
      importText.value = await file.text();
    }
    importStatus.textContent = `Ready to import ${file.name}`;
  });
  document.getElementById("import-apply").addEventListener("click", () => {
    try {
      applyImportedBytes(importFormat.value, pendingBinary || importText.value, pendingName);
      pendingBinary = null; importDialog.close();
    } catch (err) { importStatus.textContent = `Error: ${err.message || err}`; }
  });

  dropzone.addEventListener("dragover", (e) => { e.preventDefault(); dropzone.classList.add("drag-over"); });
  dropzone.addEventListener("dragleave", () => dropzone.classList.remove("drag-over"));
  dropzone.addEventListener("drop", async (e) => {
    e.preventDefault(); dropzone.classList.remove("drag-over");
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

  bindTutorialDialog({ loadPreset, setTool, switchTab, showStackIslands, openOfflineRender });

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
    window.history.replaceState(null, "", `${window.location.pathname}?scene=${encodeShare(editor.exportJson())}`);
    await navigator.clipboard?.writeText(window.location.href).catch(() => {});
    showToast("Share link copied to URL");
  });
  document.getElementById("btn-expand-all").addEventListener("click", () => { collapsedFolders.clear(); renderTree(); });
  document.getElementById("btn-collapse-all").addEventListener("click", () => {
    for (const key of ["cat-Environment", "cat-Lights & Cameras", "cat-Rigid Bodies", "cat-Models & Soft Tets", "cat-Fluids, Springs & Rods", "cat-Joints"]) collapsedFolders.add(key);
    renderTree();
  });
  document.getElementById("btn-add-model").addEventListener("click", () => switchTab("model"));
  for (const btn of document.querySelectorAll("[data-add]")) {
    btn.addEventListener("click", () => { selectedId = editor.addNode(btn.dataset.add); syncDoc(); renderAll(); showToast(`Added ${btn.dataset.add}`); });
  }
  for (const btn of document.querySelectorAll("[data-tool]")) btn.addEventListener("click", () => setTool(btn.dataset.tool));
  for (const tab of ["object", "model", "physics", "render"]) document.getElementById(`tab-${tab}`).addEventListener("click", () => switchTab(tab));

  window.DimensionStudio = {
    getSchema: () => JSON.parse(Editor.studioSchemaJson()),
    getState: () => JSON.parse(editor.exportJson()),
    getStats: () => JSON.parse(editor.statsJson()),
    getDebugOverlays: () => JSON.parse(editor.debugOverlaysJson()),
    exportScene: () => editor.exportPrettyJson(),
    loadScene: (jsonOrObj) => {
      editor.importJson(typeof jsonOrObj === "string" ? jsonOrObj : JSON.stringify(jsonOrObj));
      viewport.meshCache.clear(); syncDoc(); renderAll();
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
        case "set_solver": inspectorCtx.saveSim({ solver: cmd.solver }); renderPhysicsInspector(panePhysics, inspectorCtx); break;
        case "set_render": inspectorCtx.saveRender({ algorithm: cmd.algorithm }); renderRenderInspector(paneRender, inspectorCtx); break;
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
      editor.importJson(decodeShare(shared)); viewport.meshCache.clear(); syncDoc();
      showToast("Loaded shared scene");
    } catch { showToast("Could not decode shared scene link"); }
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
