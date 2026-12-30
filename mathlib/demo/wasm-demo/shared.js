/**
 * mathlib WASM demo — shared utilities, DOM helpers, canvas helpers.
 * Import from domain pages: import { initLib, byId, ... } from '../shared.js';
 */

/** Default padding (px) for canvas drawing; use for margins in all chart/grid helpers. */
export const CANVAS_PADDING = 40;

export function getCanvasThemeColors() {
  try {
    const root = document.documentElement;
    const s = getComputedStyle(root);
    return {
      bg: (s.getPropertyValue("--canvas-bg") || "#fff").trim(),
      stroke: (s.getPropertyValue("--canvas-stroke") || "#212529").trim(),
      barPos: (s.getPropertyValue("--canvas-bar-pos") || "#0d6efd").trim(),
      barNeg: (s.getPropertyValue("--canvas-bar-neg") || "#fd7e14").trim(),
    };
  } catch (_) {
    return { bg: "#fff", stroke: "#212529", barPos: "#0d6efd", barNeg: "#fd7e14" };
  }
}

export const needHttp =
  "This page must be served over HTTP. Do not open the HTML file directly (file://).\n\nFrom the mathlib folder run:  npx serve .\nThen open:  /wasm-demo/";
export const needBuild =
  "Cannot load pkg/mathlib.js. Build it first (from repo root):  just wasm-build\nThen refresh.";
export const needRebuild =
  "This demo requires a rebuild. From repo root run:  just wasm-build\nThen refresh the page.";

export function byId(id) {
  return document.getElementById(id);
}

/** Create example selector buttons; onSelect(i) is called when user picks example i. */
export function bindExampleSelector(containerId, labels, onSelect) {
  const container = byId(containerId);
  if (!container) return;
  container.innerHTML = "";
  labels.forEach((label, i) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = label;
    btn.addEventListener("click", () => {
      container.querySelectorAll("button").forEach((b, j) => b.classList.toggle("active", j === i));
      onSelect(i);
    });
    container.appendChild(btn);
  });
  if (labels.length > 0) container.querySelector("button").classList.add("active");
}

export function showError(message) {
  const callout = byId("error-callout");
  const pre = byId("error-message");
  if (callout && pre) {
    pre.textContent = message;
    callout.style.display = "block";
  }
}

/** Scale 2D points to canvas coordinates (y flipped). */
export function scaleToCanvas(points, width, height, padding) {
  if (points.length === 0) return [];
  let minX = points[0][0], maxX = minX, minY = points[0][1], maxY = minY;
  for (const p of points) {
    minX = Math.min(minX, p[0]);
    maxX = Math.max(maxX, p[0]);
    minY = Math.min(minY, p[1]);
    maxY = Math.max(maxY, p[1]);
  }
  const rangeX = maxX - minX || 1;
  const rangeY = maxY - minY || 1;
  const pad = padding ?? 20;
  const w = width - 2 * pad;
  const h = height - 2 * pad;
  return points.map((p) => [
    pad + ((p[0] - minX) / rangeX) * w,
    height - pad - ((p[1] - minY) / rangeY) * h,
  ]);
}

/** Render column-major f64 matrix as HTML table (rows x cols). */
export function renderMatrixHTML(rows, cols, data) {
  let html = '<table class="matrix-table"><tbody>';
  for (let i = 0; i < rows; i++) {
    html += "<tr>";
    for (let j = 0; j < cols; j++)
      html += "<td>" + (data[j * rows + i].toFixed(2)) + "</td>";
    html += "</tr>";
  }
  html += "</tbody></table>";
  return html;
}

/**
 * Render column-major matrix as HTML table with colored cells.
 * options: { colorBy: 'value' | 'structure', structure: 'lower' | 'upper' | 'full' }
 * - colorBy 'value': heatmap from min (light) to max (dark); zeros get a distinct light tint.
 * - colorBy 'structure': structure 'lower' = lower triangle + diagonal one tint, upper another; 'upper' opposite; 'full' no structure tint.
 * @param {number} rows
 * @param {number} cols
 * @param {number[]} data - column-major
 * @param {{ colorBy?: string, structure?: string }} options
 */
export function renderMatrixHTMLWithColors(rows, cols, data, options = {}) {
  const colorBy = options.colorBy || "value";
  const structure = options.structure || "full";
  const decimals = options.decimals != null ? options.decimals : 2;
  let minVal = data[0];
  let maxVal = data[0];
  for (let k = 0; k < data.length; k++) {
    const v = data[k];
    if (v < minVal) minVal = v;
    if (v > maxVal) maxVal = v;
  }
  const range = maxVal - minVal || 1;
  function valueToHex(v) {
    const t = (v - minVal) / range;
    const r = Math.round(230 - t * 120);
    const g = Math.round(240 - t * 150);
    const b = Math.round(255 - t * 80);
    return "#" + [r, g, b].map((x) => x.toString(16).padStart(2, "0")).join("");
  }
  let html = '<table class="matrix-table"><tbody>';
  for (let i = 0; i < rows; i++) {
    html += "<tr>";
    for (let j = 0; j < cols; j++) {
      const idx = j * rows + i;
      const val = data[idx];
      let bg = "#fff";
      if (colorBy === "structure" && structure !== "full") {
        const isLower = i >= j;
        const isUpper = i <= j;
        if (structure === "lower") bg = isLower ? "#e3f2fd" : "#f5f5f5";
        else if (structure === "upper") bg = isUpper ? "#e8f5e9" : "#f5f5f5";
      } else {
        if (val === 0) bg = "#fafafa";
        else bg = valueToHex(val);
      }
      const textColor = colorBy === "value" && val !== 0 && (val - minVal) / range > 0.6 ? "#fff" : "#212529";
      html += '<td style="background:' + bg + ";color:" + textColor + '">' + (Number(val).toFixed(decimals)) + "</td>";
    }
    html += "</tr>";
  }
  html += "</tbody></table>";
  return html;
}

/** Render 4×4 column-major float array as HTML table (for WasmMatrix32). */
export function renderMatrix4x4Float(data) {
  const rows = 4;
  const cols = 4;
  const arr = Array.isArray(data) ? data : Array.from(data);
  let html = '<table class="matrix-table"><tbody>';
  for (let i = 0; i < rows; i++) {
    html += "<tr>";
    for (let j = 0; j < cols; j++)
      html += "<td>" + (arr[j * rows + i].toFixed(4)) + "</td>";
    html += "</tr>";
  }
  html += "</tbody></table>";
  return html;
}

/** Circular layout: return array of [x, y] in pixel coords for n nodes. */
export function graphNodePositions(n, width, height, padding) {
  const cx = width / 2;
  const cy = height / 2;
  const r = Math.min(width, height) / 2 - (padding ?? CANVAS_PADDING);
  const out = [];
  for (let i = 0; i < n; i++) {
    const angle = (2 * Math.PI * i) / n - Math.PI / 2;
    out.push([cx + r * Math.cos(angle), cy + r * Math.sin(angle)]);
  }
  return out;
}

/** Grid layout: return array of [x, y] in pixel coords for rows×cols nodes (row-major: node i = r*cols+c). */
export function graphGridNodePositions(rows, cols, width, height, padding) {
  const pad = padding ?? CANVAS_PADDING;
  const w = width - 2 * pad;
  const h = height - 2 * pad;
  const cellW = cols > 1 ? w / (cols - 1) : w;
  const cellH = rows > 1 ? h / (rows - 1) : h;
  const out = [];
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const x = pad + c * cellW;
      const y = pad + r * cellH;
      out.push([x, y]);
    }
  }
  return out;
}

/** Max nodes for full grid rendering; larger grids show a placeholder instead. */
const GRID_DRAW_MAX_NODES = 400;

/**
 * Draw grid graph on canvas. edges = [u,v,w,...]; pathNodes = ordered path; source/target styled.
 * For 20x20, weight labels are omitted to avoid clutter. For grids > 400 nodes, draws a placeholder only.
 */
export function drawGridGraphOnCanvas(ctx, width, height, rows, cols, edges, pathNodes, distances, source, target) {
  const n = rows * cols;
  if (n > GRID_DRAW_MAX_NODES) {
    const theme = getCanvasThemeColors();
    ctx.fillStyle = theme.bg;
    ctx.fillRect(0, 0, width, height);
    if (pathNodes != null && pathNodes.length > 0) {
      const pad = CANVAS_PADDING;
      const w = width - 2 * pad;
      const h = height - 2 * pad;
      const cellW = cols > 1 ? w / (cols - 1) : w;
      const cellH = rows > 1 ? h / (rows - 1) : h;
      const toX = (node) => pad + (node % cols) * cellW;
      const toY = (node) => pad + Math.floor(node / cols) * cellH;
      ctx.strokeStyle = theme.barPos;
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.moveTo(toX(pathNodes[0]), toY(pathNodes[0]));
      for (let i = 1; i < pathNodes.length; i++) {
        ctx.lineTo(toX(pathNodes[i]), toY(pathNodes[i]));
      }
      ctx.stroke();
      ctx.fillStyle = "#198754";
      ctx.beginPath();
      ctx.arc(toX(pathNodes[0]), toY(pathNodes[0]), 6, 0, 2 * Math.PI);
      ctx.fill();
      ctx.fillStyle = "#dc3545";
      ctx.beginPath();
      ctx.arc(toX(pathNodes[pathNodes.length - 1]), toY(pathNodes[pathNodes.length - 1]), 6, 0, 2 * Math.PI);
      ctx.fill();
    } else {
      ctx.fillStyle = theme.stroke;
      ctx.font = "14px \"DM Sans\", system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText("Grid too large to draw (" + n + " nodes). See output below.", width / 2, height / 2);
    }
    return;
  }
  const positions = graphGridNodePositions(rows, cols, width, height, CANVAS_PADDING);
  const pathSet = new Set();
  for (let k = 0; k < pathNodes.length - 1; k++) {
    pathSet.add(pathNodes[k] + "," + pathNodes[k + 1]);
    pathSet.add(pathNodes[k + 1] + "," + pathNodes[k]);
  }

  let minW = Infinity;
  let maxW = -Infinity;
  for (let i = 0; i < edges.length; i += 3) {
    const w = edges[i + 2];
    if (Number.isFinite(w)) {
      minW = Math.min(minW, w);
      maxW = Math.max(maxW, w);
    }
  }
  const hasWeightRange = Number.isFinite(minW) && Number.isFinite(maxW) && maxW > minW;
  const weightRange = hasWeightRange ? maxW - minW : 1;

  function weightToColor(w) {
    if (!hasWeightRange) return "#94a3b8";
    const t = Number.isFinite(w) ? (w - minW) / weightRange : 0;
    const t1 = Math.max(0, Math.min(1, t));
    const r = Math.round(34 + (220 - 34) * t1);
    const g = Math.round(197 + (38 - 197) * t1);
    const b = Math.round(94 + (38 - 94) * t1);
    return "rgb(" + r + "," + g + "," + b + ")";
  }

  function formatWeight(w) {
    if (w >= 1000 && w % 1 === 0) return w >= 1e6 ? "1e" + Math.round(Math.log10(w)) : String(Math.round(w));
    if (Number(w) === w && w % 1 === 0) return String(w);
    return w.toFixed(1);
  }

  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, width, height);

  const pathColor = "#2563eb";
  const nodeStroke = theme.stroke;
  const showWeights = rows * cols <= 100;
  const drawn = new Set();

  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i];
    const v = edges[i + 1];
    const w = edges[i + 2];
    const key = u < v ? u + "," + v : v + "," + u;
    if (drawn.has(key)) continue;
    drawn.add(key);
    const onPath = pathSet.has(u + "," + v) || pathSet.has(v + "," + u);
    const [x1, y1] = positions[u];
    const [x2, y2] = positions[v];
    ctx.strokeStyle = onPath ? pathColor : weightToColor(w);
    ctx.lineWidth = onPath ? 4 : 2;
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
    if (showWeights) {
      ctx.font = "10px \"DM Sans\", system-ui, sans-serif";
      ctx.fillStyle = w >= 500 ? "#1e293b" : "#475569";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      const mx = (x1 + x2) / 2;
      const my = (y1 + y2) / 2;
      ctx.fillText(formatWeight(w), mx, my);
    }
  }

  if (hasWeightRange && edges.length > 0 && n <= 100) {
    ctx.font = "11px \"DM Sans\", system-ui, sans-serif";
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    const legY = height - 20;
    ctx.fillStyle = theme.stroke;
    ctx.fillText("Weight: low ", 8, legY);
    const lowX = ctx.measureText("Weight: low ").width + 8;
    ctx.strokeStyle = weightToColor(minW);
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.moveTo(lowX, legY + 4);
    ctx.lineTo(lowX + 24, legY + 4);
    ctx.stroke();
    ctx.fillStyle = theme.stroke;
    ctx.fillText(" → high ", lowX + 28, legY);
    const highX = lowX + 28 + ctx.measureText(" → high ").width;
    ctx.strokeStyle = weightToColor(maxW);
    ctx.beginPath();
    ctx.moveTo(highX, legY + 4);
    ctx.lineTo(highX + 24, legY + 4);
    ctx.stroke();
    ctx.fillText(" (" + formatWeight(minW) + "–" + formatWeight(maxW) + ")", highX + 28, legY);
  }

  const cellW = cols > 1 ? (width - 2 * CANVAS_PADDING) / (cols - 1) : 20;
  const cellH = rows > 1 ? (height - 2 * CANVAS_PADDING) / (rows - 1) : 20;
  const nodeRadius = Math.min(cellW, cellH) * 0.25;
  const showDistOnCells = rows * cols <= 25;

  for (let i = 0; i < n; i++) {
    const [x, y] = positions[i];
    let fill = theme.bg;
    if (i === source) fill = "#198754";
    else if (i === target) fill = "#dc3545";
    ctx.fillStyle = fill;
    ctx.strokeStyle = nodeStroke;
    ctx.lineWidth = i === source || i === target ? 2.5 : 1;
    ctx.beginPath();
    ctx.arc(x, y, Math.max(3, nodeRadius), 0, 2 * Math.PI);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = i === source || i === target ? "#fff" : nodeStroke;
    ctx.font = (rows * cols <= 25 ? "11px" : "9px") + " \"DM Sans\", system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const dist = distances[i];
    if (i === source) {
      ctx.fillText("S", x, y);
    } else if (i === target) {
      ctx.fillText("T", x, y);
    } else if (showDistOnCells && dist != null && dist !== Infinity && Number.isFinite(dist)) {
      ctx.fillText(dist % 1 === 0 ? String(dist) : dist.toFixed(0), x, y);
    }
  }
}

export const COLOR_PALETTE = [
  "#0d6efd", "#dc3545", "#198754", "#fd7e14", "#6f42c1",
  "#20c997", "#e83e8c", "#ffc107", "#0dcaf0",
];

/**
 * Elevation-style colormap: blue (h=0) → green (h=0.5) → yellow/red (h=1).
 * Mirrors mathlib colormap::height_to_rgb. h is clamped to [0, 1].
 * @param {number} h - value in [0, 1]
 * @returns {[number, number, number]} [r, g, b] in 0..255
 */
export function heightToRgb(h) {
  const t = Math.max(0, Math.min(1, h));
  let r, g, b;
  if (t < 0.5) {
    r = 0;
    g = Math.round(255 * 2 * t);
    b = 255;
  } else {
    r = Math.round(255 * 2 * (t - 0.5));
    g = 255;
    b = Math.round(255 * 2 * (1 - t));
  }
  return [r, g, b];
}

/** Draw weighted directed graph on canvas. pathNodes = ordered list of node ids on shortest path. */
export function drawGraphOnCanvas(ctx, width, height, n, edges, pathNodes, distances, source) {
  const positions = graphNodePositions(n, width, height, CANVAS_PADDING);
  const pathSet = new Set();
  for (let k = 0; k < pathNodes.length - 1; k++)
    pathSet.add(pathNodes[k] + "," + pathNodes[k + 1]);

  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, width, height);

  const edgeColor = "#adb5bd";
  const pathColor = theme.barPos;
  const nodeFill = theme.bg;
  const nodeStroke = theme.stroke;
  const nodeRadius = 14;
  const pathRadius = 16;

  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i], v = edges[i + 1], w = edges[i + 2];
    const onPath = pathSet.has(u + "," + v);
    const [x1, y1] = positions[u];
    const [x2, y2] = positions[v];
    ctx.strokeStyle = onPath ? pathColor : edgeColor;
    ctx.lineWidth = onPath ? 3 : 1.5;
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  }

  for (let i = 0; i < n; i++) {
    const [x, y] = positions[i];
    const r = i === source ? pathRadius : nodeRadius;
    ctx.fillStyle = nodeFill;
    ctx.strokeStyle = nodeStroke;
    ctx.lineWidth = i === source ? 2.5 : 1.5;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, 2 * Math.PI);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = nodeStroke;
    ctx.font = "12px \"DM Sans\", system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(String(i), x, y);
    const dist = distances[i];
    if (dist != null && dist !== Infinity) {
      ctx.font = "10px \"DM Sans\", system-ui, sans-serif";
      ctx.fillStyle = "#6c757d";
      ctx.fillText("d=" + Number(dist).toFixed(0), x, y + 20);
    }
  }

  ctx.font = "11px \"DM Sans\", system-ui, sans-serif";
  ctx.fillStyle = "#495057";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i], v = edges[i + 1], w = edges[i + 2];
    const [x1, y1] = positions[u], [x2, y2] = positions[v];
    const mx = (x1 + x2) / 2, my = (y1 + y2) / 2;
    ctx.fillText(Number(w) === w && w % 1 === 0 ? String(w) : w.toFixed(1), mx, my);
  }
}

/** Draw graph with vertex colors. colors = array of color indices. */
export function drawGraphColoringOnCanvas(ctx, width, height, n, edges, colors) {
  const positions = graphNodePositions(n, width, height, CANVAS_PADDING);
  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, width, height);
  const edgeColor = "#adb5bd";
  const nodeStroke = theme.stroke;
  const nodeRadius = 14;
  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i], v = edges[i + 1], w = edges[i + 2];
    const [x1, y1] = positions[u], [x2, y2] = positions[v];
    ctx.strokeStyle = edgeColor;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  }
  for (let i = 0; i < n; i++) {
    const [x, y] = positions[i];
    const ci = (colors && colors[i] != null) ? colors[i] % COLOR_PALETTE.length : 0;
    ctx.fillStyle = COLOR_PALETTE[ci];
    ctx.strokeStyle = nodeStroke;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(x, y, nodeRadius, 0, 2 * Math.PI);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = "#fff";
    ctx.font = "12px \"DM Sans\", system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(String(i), x, y);
  }
  ctx.font = "11px \"DM Sans\", system-ui, sans-serif";
  ctx.fillStyle = "#495057";
  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i], v = edges[i + 1], w = edges[i + 2];
    const [x1, y1] = positions[u], [x2, y2] = positions[v];
    const mx = (x1 + x2) / 2, my = (y1 + y2) / 2;
    ctx.fillText(Number(w) === w && w % 1 === 0 ? String(w) : w.toFixed(1), mx, my);
  }
}

/** Draw graph with BFS/DFS order labels. order = visit order, depth = optional depth array. */
export function drawGraphTreeOnCanvas(ctx, width, height, n, edges, order, depth, source) {
  const positions = graphNodePositions(n, width, height, CANVAS_PADDING);
  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, width, height);
  const edgeColor = "#adb5bd";
  const nodeFill = theme.bg;
  const nodeStroke = theme.stroke;
  const nodeRadius = 14;
  const orderRank = {};
  if (order) for (let i = 0; i < order.length; i++) orderRank[order[i]] = i;
  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i], v = edges[i + 1], w = edges[i + 2];
    const [x1, y1] = positions[u], [x2, y2] = positions[v];
    ctx.strokeStyle = edgeColor;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
    ctx.stroke();
  }
  for (let i = 0; i < n; i++) {
    const [x, y] = positions[i];
    ctx.fillStyle = nodeFill;
    ctx.strokeStyle = nodeStroke;
    ctx.lineWidth = i === source ? 2.5 : 1.5;
    ctx.beginPath();
    ctx.arc(x, y, nodeRadius, 0, 2 * Math.PI);
    ctx.fill();
    ctx.stroke();
    ctx.fillStyle = nodeStroke;
    ctx.font = "12px \"DM Sans\", system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(String(i), x, y - 6);
    if (orderRank[i] != null) {
      ctx.font = "10px \"DM Sans\", system-ui, sans-serif";
      ctx.fillStyle = "#6c757d";
      ctx.fillText("ord=" + orderRank[i], x, y + 8);
    }
    if (depth && depth[i] != null && depth[i] !== 4294967295) {
      ctx.fillText("d=" + depth[i], x, y + 20);
    }
  }
  ctx.font = "11px \"DM Sans\", system-ui, sans-serif";
  ctx.fillStyle = "#495057";
  for (let i = 0; i < edges.length; i += 3) {
    const u = edges[i], v = edges[i + 1], w = edges[i + 2];
    const [x1, y1] = positions[u], [x2, y2] = positions[v];
    const mx = (x1 + x2) / 2, my = (y1 + y2) / 2;
    ctx.fillText(Number(w) === w && w % 1 === 0 ? String(w) : w.toFixed(1), mx, my);
  }
}

/** Draw storage layout grid: 3×3 matrix with cells colored by flat-array index. storage = "column" | "row". */
export function drawStorageGrid(ctx, width, height, rows, cols, storage, values) {
  const theme = getCanvasThemeColors();
  const palette = [
    "#e3f2fd", "#bbdefb", "#90caf9",
    "#ffebee", "#ffcdd2", "#ef9a9a",
    "#e8f5e9", "#c8e6c9", "#a5d6a7",
  ];
  const cellW = Math.min(60, (width - 2 * CANVAS_PADDING) / cols);
  const cellH = Math.min(50, (height - 2 * CANVAS_PADDING) / rows);
  const startX = (width - cellW * cols) / 2;
  const startY = CANVAS_PADDING;
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, width, height);
  for (let i = 0; i < rows; i++) {
    for (let j = 0; j < cols; j++) {
      const idx = storage === "column" ? j * rows + i : i * cols + j;
      const val = storage === "column" ? values[j * rows + i] : values[i * cols + j];
      const x = startX + j * cellW;
      const y = startY + i * cellH;
      ctx.fillStyle = palette[idx % palette.length];
      ctx.strokeStyle = theme.stroke;
      ctx.lineWidth = 1;
      ctx.fillRect(x, y, cellW, cellH);
      ctx.strokeRect(x, y, cellW, cellH);
      ctx.fillStyle = theme.stroke;
      ctx.font = "14px \"DM Sans\", system-ui, sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(val), x + cellW / 2, y + cellH / 2 - 6);
      ctx.font = "10px \"DM Sans\", system-ui, sans-serif";
      ctx.fillStyle = "#6c757d";
      ctx.fillText("[" + idx + "]", x + cellW / 2, y + cellH / 2 + 8);
    }
  }
}

/**
 * Draw a crisp, DPR-scaled sparse matrix and its CSR (Compressed Sparse Row) arrays side by side.
 * triplets: array of [row, col, value]. Adapts automatically to light and dark themes.
 */
export function drawSparseCSRDiagram(canvasId, width, height, matrixRows, matrixCols, triplets) {
  const canvas = byId(canvasId);
  if (!canvas) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.round(width * dpr);
  canvas.height = Math.round(height * dpr);
  canvas.style.width = "100%";
  canvas.style.maxWidth = `${width}px`;
  canvas.style.height = "auto";
  canvas.style.aspectRatio = `${width} / ${height}`;
  const ctx = canvas.getContext("2d");
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  const theme = getCanvasThemeColors();
  const isDark = document.documentElement.getAttribute("data-theme") === "dark" ||
    /^#(?:0|1|2)/i.test(theme.bg);

  const colors = isDark
    ? {
        bg: "#111728",
        border: "#2a3552",
        text: "#e6ecf8",
        muted: "#8b9ab8",
        zeroBg: "#1b2338",
        zeroBorder: "#2d3a58",
        zeroText: "#6c7b99",
        ptrBg: "#1f2a44",
        ptrBorder: "#4a5e8c",
        pillBg: "#19223a",
        arrow: "#7c93c3",
      }
    : {
        bg: "#f8faff",
        border: "#cfd9ea",
        text: "#152036",
        muted: "#5b6b87",
        zeroBg: "#eef2f8",
        zeroBorder: "#d5deec",
        zeroText: "#8a98b0",
        ptrBg: "#e8f0fe",
        ptrBorder: "#8fb0ea",
        pillBg: "#edf2fb",
        arrow: "#5b739e",
      };

  const rowPalette = isDark
    ? ["#3b82f6", "#f97316", "#8b5cf6", "#14b8a6", "#ec4899"]
    : ["#2563eb", "#ea580c", "#7c3aed", "#0d9488", "#db2777"];

  const roundRect = (x, y, w, h, r) => {
    const rad = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    ctx.moveTo(x + rad, y);
    ctx.arcTo(x + w, y, x + w, y + h, rad);
    ctx.arcTo(x + w, y + h, x, y + h, rad);
    ctx.arcTo(x, y + h, x, y, rad);
    ctx.arcTo(x, y, x + w, y, rad);
    ctx.closePath();
  };

  // Card background
  roundRect(0.5, 0.5, width - 1, height - 1, 10);
  ctx.fillStyle = colors.bg;
  ctx.fill();
  ctx.strokeStyle = colors.border;
  ctx.lineWidth = 1;
  ctx.stroke();

  const matrix = Array.from({ length: matrixRows }, () => Array(matrixCols).fill(0));
  const nonZeroSet = new Set();
  for (const [r, c, val] of triplets) {
    if (r >= 0 && r < matrixRows && c >= 0 && c < matrixCols && val !== 0) {
      matrix[r][c] = val;
      nonZeroSet.add(`${r},${c}`);
    }
  }

  const sortedTriplets = triplets
    .filter(([r, c, val]) => r >= 0 && r < matrixRows && c >= 0 && c < matrixCols && val !== 0)
    .slice()
    .sort((a, b) => (a[0] !== b[0] ? a[0] - b[0] : a[1] - b[1]));

  const rowPtr = [0];
  for (let i = 0; i < matrixRows; i++) {
    rowPtr.push(rowPtr[i] + sortedTriplets.filter(([r]) => r === i).length);
  }
  const colInd = sortedTriplets.map(([, c]) => c);
  const values = sortedTriplets.map(([, , v]) => v);
  const entryRow = sortedTriplets.map(([r]) => r);

  const fontBody = '600 13px "DM Sans", system-ui, -apple-system, sans-serif';
  const fontMono = '600 11px ui-monospace, "Cascadia Code", Menlo, monospace';
  const fontSmall = '500 10px ui-monospace, "Cascadia Code", Menlo, monospace';

  // Left: Dense Matrix grid
  const leftX = 44;
  const topLabelY = 26;
  const gridY = 58;
  const cellGap = 6;
  const cellSize = Math.max(24, Math.min(44, Math.floor((144 - cellGap * (matrixCols - 1)) / matrixCols), Math.floor((152 - cellGap * (matrixRows - 1)) / matrixRows)));
  const gridW = matrixCols * cellSize + (matrixCols - 1) * cellGap;
  const gridH = matrixRows * cellSize + (matrixRows - 1) * cellGap;

  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.font = '700 12px "DM Sans", system-ui, sans-serif';
  ctx.fillStyle = colors.text;
  ctx.fillText(`Dense A (${matrixRows}×${matrixCols})`, leftX + gridW / 2, topLabelY);

  // Column indices
  ctx.font = fontSmall;
  ctx.fillStyle = colors.muted;
  for (let j = 0; j < matrixCols; j++) {
    const cx = leftX + j * (cellSize + cellGap) + cellSize / 2;
    ctx.fillText(`c${j}`, cx, gridY - 12);
  }

  // Row indices & colored indicator dots
  for (let i = 0; i < matrixRows; i++) {
    const cy = gridY + i * (cellSize + cellGap) + cellSize / 2;
    ctx.fillStyle = rowPalette[i % rowPalette.length];
    ctx.font = '700 10px ui-monospace, "Cascadia Code", Menlo, monospace';
    ctx.textAlign = "right";
    ctx.fillText(`r${i}`, leftX - 10, cy);
  }

  ctx.textAlign = "center";
  for (let i = 0; i < matrixRows; i++) {
    const rc = rowPalette[i % rowPalette.length];
    for (let j = 0; j < matrixCols; j++) {
      const x = leftX + j * (cellSize + cellGap);
      const y = gridY + i * (cellSize + cellGap);
      const nz = nonZeroSet.has(`${i},${j}`);
      roundRect(x, y, cellSize, cellSize, 7);
      if (nz) {
        ctx.fillStyle = rc;
        ctx.fill();
        ctx.fillStyle = "#ffffff";
        ctx.font = fontBody;
      } else {
        ctx.fillStyle = colors.zeroBg;
        ctx.fill();
        ctx.strokeStyle = colors.zeroBorder;
        ctx.lineWidth = 1;
        ctx.stroke();
        ctx.fillStyle = colors.zeroText;
        ctx.font = '500 12px "DM Sans", system-ui, sans-serif';
      }
      ctx.fillText(String(matrix[i][j]), x + cellSize / 2, y + cellSize / 2 + 0.5);
    }
  }

  // Center arrow
  const arrowStartX = leftX + gridW + 18;
  const arrowEndX = arrowStartX + 34;
  const arrowY = gridY + gridH / 2;
  ctx.strokeStyle = colors.arrow;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(arrowStartX, arrowY);
  ctx.lineTo(arrowEndX - 6, arrowY);
  ctx.stroke();
  ctx.fillStyle = colors.arrow;
  ctx.beginPath();
  ctx.moveTo(arrowEndX, arrowY);
  ctx.lineTo(arrowEndX - 8, arrowY - 5);
  ctx.lineTo(arrowEndX - 8, arrowY + 5);
  ctx.closePath();
  ctx.fill();
  ctx.font = '700 10px "DM Sans", system-ui, sans-serif';
  ctx.fillStyle = colors.muted;
  ctx.textAlign = "center";
  ctx.fillText("CSR", (arrowStartX + arrowEndX) / 2, arrowY - 12);

  // Right: CSR Arrays
  const rightAreaX = arrowEndX + 18;
  const labelW = 62;
  const arrX = rightAreaX + labelW;
  const maxArrW = Math.max(120, width - arrX - 22);
  const maxLen = Math.max(rowPtr.length, colInd.length, values.length, 1);
  const boxGap = 6;
  const boxW = Math.max(24, Math.min(40, Math.floor((maxArrW - boxGap * (maxLen - 1)) / maxLen)));
  const boxH = 30;

  ctx.textAlign = "left";
  ctx.font = '700 12px "DM Sans", system-ui, sans-serif';
  ctx.fillStyle = colors.text;
  ctx.fillText("Compressed Sparse Row", rightAreaX, topLabelY);

  // Array index ticks above row_ptr
  ctx.font = fontSmall;
  ctx.fillStyle = colors.muted;
  ctx.textAlign = "center";
  for (let k = 0; k < maxLen; k++) {
    ctx.fillText(String(k), arrX + k * (boxW + boxGap) + boxW / 2, gridY - 10);
  }

  function drawRow(label, arr, y, styleForIdx) {
    ctx.textAlign = "left";
    ctx.font = fontMono;
    ctx.fillStyle = colors.text;
    ctx.fillText(label, rightAreaX, y + boxH / 2 + 0.5);

    ctx.textAlign = "center";
    for (let k = 0; k < arr.length; k++) {
      const bx = arrX + k * (boxW + boxGap);
      const st = styleForIdx(k);
      roundRect(bx, y, boxW, boxH, 6);
      ctx.fillStyle = st.bg;
      ctx.fill();
      if (st.border) {
        ctx.strokeStyle = st.border;
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      ctx.fillStyle = st.fg;
      ctx.font = fontBody;
      ctx.fillText(String(arr[k]), bx + boxW / 2, y + boxH / 2 + 0.5);
    }
  }

  const row1Y = gridY;
  const row2Y = gridY + 46;
  const row3Y = gridY + 90;

  drawRow("row_ptr", rowPtr, row1Y, () => ({
    bg: colors.ptrBg,
    border: colors.ptrBorder,
    fg: colors.text,
  }));

  drawRow("col_ind", colInd, row2Y, (k) => ({
    bg: rowPalette[entryRow[k] % rowPalette.length],
    border: null,
    fg: "#ffffff",
  }));

  drawRow("values", values, row3Y, (k) => ({
    bg: rowPalette[entryRow[k] % rowPalette.length],
    border: null,
    fg: "#ffffff",
  }));

  // Color-coded row-slice brackets under values showing row_ptr[r]..row_ptr[r+1]
  const bracketY = row3Y + boxH + 7;
  for (let r = 0; r < matrixRows; r++) {
    const start = rowPtr[r];
    const end = rowPtr[r + 1];
    if (end <= start) continue;
    const x0 = arrX + start * (boxW + boxGap) + 2;
    const x1 = arrX + (end - 1) * (boxW + boxGap) + boxW - 2;
    const rc = rowPalette[r % rowPalette.length];
    ctx.strokeStyle = rc;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(x0, bracketY - 3);
    ctx.lineTo(x0, bracketY + 2);
    ctx.lineTo(x1, bracketY + 2);
    ctx.lineTo(x1, bracketY - 3);
    ctx.stroke();

    ctx.fillStyle = rc;
    ctx.font = '700 9px ui-monospace, "Cascadia Code", Menlo, monospace';
    ctx.textAlign = "center";
    ctx.fillText(`r${r}`, (x0 + x1) / 2, bracketY + 12);
  }

  // Footer summary pill
  const totalCells = matrixRows * matrixCols;
  const nnz = values.length;
  const skipped = totalCells - nnz;
  const summary = `${nnz} non-zeros stored / ${totalCells} cells · ${skipped} zeros skipped`;
  const pillW = Math.min(width - 40, 340);
  const pillH = 24;
  const pillX = (width - pillW) / 2;
  const pillY = height - 34;
  roundRect(pillX, pillY, pillW, pillH, 12);
  ctx.fillStyle = colors.pillBg;
  ctx.fill();
  ctx.strokeStyle = colors.border;
  ctx.lineWidth = 1;
  ctx.stroke();
  ctx.fillStyle = colors.muted;
  ctx.font = '600 11px "DM Sans", system-ui, sans-serif';
  ctx.textAlign = "center";
  ctx.fillText(summary, width / 2, pillY + pillH / 2 + 0.5);
}

/** Draw vector bar chart (reusable). */
export function drawVectorBarsGeneric(canvasId, c) {
  const canvas = byId(canvasId);
  if (!canvas) return;
  const w = canvas.width, h = canvas.height;
  const ctx = canvas.getContext("2d");
  const theme = getCanvasThemeColors();
  ctx.fillStyle = theme.bg;
  ctx.fillRect(0, 0, w, h);
  const n = c.length;
  if (n === 0) return;
  const pad = CANVAS_PADDING;
  const barW = Math.max(2, (w - 2 * pad) / n - 4);
  const maxAbs = Math.max(1e-10, ...c.map((x) => Math.abs(x)));
  const scale = (h - 2 * pad) / 2 / maxAbs;
  const midY = h / 2;
  for (let i = 0; i < n; i++) {
    const x = pad + i * ((w - 2 * pad) / n) + 2;
    const val = c[i];
    const bh = val * scale;
    ctx.fillStyle = val >= 0 ? theme.barPos : theme.barNeg;
    ctx.fillRect(x, val >= 0 ? midY - bh : midY, barW, Math.abs(bh));
  }
  ctx.strokeStyle = theme.stroke;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, midY);
  ctx.lineTo(w, midY);
  ctx.stroke();
}

let library;

/** Load WASM lib; call from domain page. Path relative to shared.js (same dir as pkg). It is loaded only once. */
export function initLib() {
  library ??= import("./pkg/mathlib.js").then(async (lib) => {
    await lib.default();
    return lib;
  });
  return library;
}
