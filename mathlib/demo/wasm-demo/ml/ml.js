/**
 * mathlib WASM demo — ML (K-means, PCA, SVM, DBSCAN).
 */
import {
  initLib, byId, showError, needBuild, needRebuild,
  bindExampleSelector, scaleToCanvas,
} from "../shared.js";

// The examples are lists of points. Random numbers come from a fixed row, so every visit shows the same picture.
let seed = 7;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;

/** `count` points around `center`, up to about `spread` away in every direction. */
function blob(center, spread, count) {
  return Array.from({ length: count }, () => center.map((c, i) =>
    c + (random() + random() + random() - 1.5) * (spread[i] ?? spread)));
}

/** `count` points on an arc from angle `from` to `to` (in turns), a little off the line. */
function arc([x, y], radius, from, to, count) {
  return Array.from({ length: count }, (_, i) => {
    const angle = 2 * Math.PI * (from + ((to - from) * i) / (count - 1));
    const r = radius + (random() - 0.5) * 0.25;
    return [x + r * Math.cos(angle), y + r * Math.sin(angle)];
  });
}

/** One of each list in turn. K-means starts with the first k points, so they should not be neighbors. */
const mix = (...lists) => lists[0].flatMap((_, i) => lists.map((list) => list[i]));

/** One row per point. `fromArray` reads its numbers column by column. */
const toMatrix = (Matrix, points) =>
  Matrix.fromArray(points.length, points[0].length, points[0].flatMap((_, j) => points.map((p) => p[j])));

function project3dTo2d(points) {
  return points.map((p) => [p[0] + 0.3 * (p[2] || 0), p[1] + 0.2 * (p[2] || 0)]);
}

function drawPcaCanvas(ctx, pointsP) {
  const scaledP = scaleToCanvas(pointsP, 320, 280);
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, 320, 280);
  let cx = 0, cy = 0;
  for (const p of scaledP) { cx += p[0]; cy += p[1]; }
  cx /= scaledP.length; cy /= scaledP.length;
  const pad = 20;
  const halfW = 0.4 * (320 - 2 * pad);
  const halfH = 0.4 * (280 - 2 * pad);
  ctx.strokeStyle = "#dc3545";
  ctx.lineWidth = 2;
  ctx.setLineDash([4, 4]);
  ctx.beginPath();
  ctx.moveTo(cx - halfW, cy);
  ctx.lineTo(cx + halfW, cy);
  ctx.stroke();
  ctx.strokeStyle = "#0d6efd";
  ctx.beginPath();
  ctx.moveTo(cx, cy - halfH);
  ctx.lineTo(cx, cy + halfH);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.font = "10px \"DM Sans\", system-ui, sans-serif";
  ctx.fillStyle = "#dc3545";
  ctx.fillText("PC1", cx + halfW + 4, cy + 4);
  ctx.fillStyle = "#0d6efd";
  ctx.fillText("PC2", cx + 4, cy - halfH - 4);
  ctx.fillStyle = "#0d6efd";
  for (const p of scaledP) { ctx.beginPath(); ctx.arc(p[0], p[1], 5, 0, 6.28); ctx.fill(); }
}

function drawSvmCanvas(r, kernel, predictFn) {
  const canvas = byId("canvas-svm");
  if (!canvas) return;
  const w = canvas.width;
  const h = canvas.height;
  const ctxS = canvas.getContext("2d");
  ctxS.fillStyle = "#fff";
  ctxS.fillRect(0, 0, w, h);
  const n = r.pointsS.length;
  let minX = r.pointsS[0][0], maxX = minX, minY = r.pointsS[0][1], maxY = minY;
  for (const p of r.pointsS) {
    minX = Math.min(minX, p[0]); maxX = Math.max(maxX, p[0]);
    minY = Math.min(minY, p[1]); maxY = Math.max(maxY, p[1]);
  }
  // One scale for the areas, the line and the points.
  const scale = 0.8 * Math.min(w / (maxX - minX || 1), h / (maxY - minY || 1));
  const toX = (px) => (px - w / 2) / scale + (minX + maxX) / 2;
  const toY = (py) => (h / 2 - py) / scale + (minY + maxY) / 2;
  const toCanvas = ([x, y]) => [w / 2 + (x - (minX + maxX) / 2) * scale, h / 2 - (y - (minY + maxY) / 2) * scale];
  const linear = kernel === "linear" && r.w && r.bias != null;
  const getPred = (x, y) => (linear ? r.w[0] * x + r.w[1] * y + r.bias : predictFn([x, y]));
  const cell = 4;
  for (let py = 0; py < h; py += cell) {
    for (let px = 0; px < w; px += cell) {
      const pred = getPred(toX(px + cell / 2), toY(py + cell / 2));
      ctxS.fillStyle = pred >= 0 ? "rgba(13,110,253,0.22)" : "rgba(253,126,20,0.22)";
      ctxS.fillRect(px, py, cell, cell);
    }
  }
  if (linear) {
    // From the point of the line next to the middle, far enough in both directions.
    const [wx, wy] = r.w;
    const length = Math.hypot(wx, wy);
    const [mx, my] = [(minX + maxX) / 2, (minY + maxY) / 2];
    const off = (wx * mx + wy * my + r.bias) / length ** 2;
    const far = (w + h) / scale / length;
    ctxS.strokeStyle = "#000";
    ctxS.lineWidth = 2;
    ctxS.beginPath();
    ctxS.moveTo(...toCanvas([mx - off * wx - far * wy, my - off * wy + far * wx]));
    ctxS.lineTo(...toCanvas([mx - off * wx + far * wy, my - off * wy - far * wx]));
    ctxS.stroke();
  }
  const scaledS = r.pointsS.map(toCanvas);
  for (let i = 0; i < n; i++) {
    ctxS.fillStyle = r.labels[i] === 1 ? "#0d6efd" : "#fd7e14";
    ctxS.strokeStyle = "#212529";
    ctxS.lineWidth = 1;
    ctxS.beginPath();
    ctxS.arc(scaledS[i][0], scaledS[i][1], 6, 0, 6.28);
    ctxS.fill();
    ctxS.stroke();
  }
  ctxS.font = "11px \"DM Sans\", system-ui, sans-serif";
  ctxS.fillStyle = "#0d6efd";
  ctxS.fillText("+1", w - 28, 18);
  ctxS.fillStyle = "#fd7e14";
  ctxS.fillText("-1", w - 28, 32);
}

try {
  const lib = await initLib();
  const { WasmMatrix, WasmVector, WasmKmeans, WasmPca, WasmSvm, WasmDbscan } = lib;
  const WasmSvmRbf = lib.WasmSvmRbf;
  const NOISE_LABEL = lib.NOISE_LABEL;
  const WasmMatrix32 = lib.WasmMatrix32;
  const gpuAvailable = lib.gpuAvailable;

  // —— K-means ——
  const KMEANS_EXAMPLES = [
    { points: mix(blob([0, 0], 2.2, 14), blob([5, 5], 2.2, 14), blob([10, 0], 2.2, 14)), k: 3 },
    { points: mix(blob([0, 0], 3, 16), blob([10, 6], 3, 16)), k: 2 },
    { points: mix(blob([0, 0, 0], 1.5, 14), blob([5, 0, 4], 1.5, 14), blob([1, 5, 2], 1.5, 14)), k: 3 },
  ];
  const kmeansResults = KMEANS_EXAMPLES.map(({ points, k }) => {
    const km = new WasmKmeans(toMatrix(WasmMatrix, points), k, 100);
    const centroids = km.getCentroids();
    const cents = Array.from({ length: k }, (_, i) => points[0].map((_, j) => centroids.get(i, j)));
    return { labelsK: km.getLabels(), cents, pointsK: points, n: points.length, k, cols: points[0].length };
  });
  function showKmeans(i) {
    const r = kmeansResults[i];
    let centStr = "";
    for (let j = 0; j < r.k; j++) centStr += (j ? ", " : "") + "(" + r.cents[j].map((x) => Number(x).toFixed(2)).join(", ") + ")";
    byId("out-kmeans").textContent = "Labels: [" + r.labelsK.join(", ") + "]\nCentroids: " + centStr;
    const pts2d = r.cols === 3 ? project3dTo2d(r.pointsK) : r.pointsK;
    const cents2d = r.cols === 3 ? project3dTo2d(r.cents) : r.cents;
    const allK = [...pts2d, ...cents2d];
    const scaledK = scaleToCanvas(allK, 320, 280);
    const ctxK = byId("canvas-kmeans").getContext("2d");
    ctxK.fillStyle = "#fff";
    ctxK.fillRect(0, 0, 320, 280);
    const pal = ["#0d6efd", "#fd7e14", "#198754"];
    for (let i = 0; i < r.n; i++) {
      ctxK.fillStyle = pal[r.labelsK[i] % pal.length] || "#0d6efd";
      ctxK.beginPath();
      ctxK.arc(scaledK[i][0], scaledK[i][1], 5, 0, 6.28);
      ctxK.fill();
    }
    ctxK.strokeStyle = "#000";
    ctxK.lineWidth = 2;
    for (let i = r.n; i < r.n + r.k; i++) {
      ctxK.beginPath();
      ctxK.arc(scaledK[i][0], scaledK[i][1], 8, 0, 6.28);
      ctxK.stroke();
    }
  }
  bindExampleSelector("kmeans-examples", ["3 groups", "2 groups", "3 groups in 3D"], showKmeans);
  showKmeans(0);

  // —— PCA ——
  const PCA_EXAMPLES = [
    // Long in one direction and flat in the others.
    blob([0, 0, 0], [6, 2, 0.4], 40).map(([a, b, c]) => [0.8 * a - 0.6 * b, 0.6 * a + 0.8 * b, 0.3 * a + c]),
    // Two groups in four dimensions.
    [...blob([0, 0, 0, 0], 2, 20), ...blob([4, 1, 3, 2], 2, 20)],
  ];
  const useGpuTransform = typeof gpuAvailable === "function" && gpuAvailable() && typeof WasmMatrix32 !== "undefined";
  const pcaResults = await Promise.all(PCA_EXAMPLES.map(async (ex) => {
    const matP = toMatrix(WasmMatrix, ex);
    const pca = new WasmPca(matP, 2);
    const meanP = pca.getMean().toArray();
    const evP = pca.getExplainedVariance().toArray();
    let proj = null;
    if (useGpuTransform && typeof pca.transformF32GpuAsync === "function") {
      proj = await pca.transformF32GpuAsync(toMatrix(WasmMatrix32, ex));
    }
    if (proj == null) proj = pca.transform(matP);
    const pointsP = [];
    for (let i = 0; i < ex.length; i++) pointsP.push([proj.get(i, 0), proj.get(i, 1)]);
    return { meanP, evP, pointsP };
  }));
  function showPca(i) {
    const r = pcaResults[i];
    byId("out-pca").textContent =
      "Mean: [" + r.meanP.map((x) => x.toFixed(3)).join(", ") + "]\nExplained variance (2): [" + r.evP.map((x) => x.toFixed(4)).join(", ") + "]";
    drawPcaCanvas(byId("canvas-pca").getContext("2d"), r.pointsP);
  }
  bindExampleSelector("pca-examples", ["Tilted cloud (3D)", "Two groups (4D)"], showPca);
  showPca(0);

  // —— SVM ——
  /** Points of the two classes, +1 and -1. */
  const classes = (plus, minus) => ({
    points: [...plus, ...minus],
    labels: [...plus.map(() => 1), ...minus.map(() => -1)],
  });
  const SVM_LINEAR_EXAMPLES = [
    classes(blob([0, 0], 2.2, 14), blob([5, 3], 2.2, 14)),
    classes(blob([0, 0], [3, 1.4], 14), blob([1, 3.4], [3, 1.4], 14)),
  ];
  const SVM_RBF_EXAMPLES = [
    { ...classes(blob([0, 0], 0.9, 14), arc([0, 0], 2.4, 0, 0.95, 20)), gamma: 0.5 },
    { ...classes(arc([0, 0], 2, 0, 0.5, 16), arc([2, 0.8], 2, 0.5, 1, 16)), gamma: 0.8 },
  ];
  let svmKernelIndex = 0;
  let svmExampleIndex = 0;
  function getSvmExample() {
    const exs = svmKernelIndex === 0 ? SVM_LINEAR_EXAMPLES : SVM_RBF_EXAMPLES;
    return exs[svmExampleIndex];
  }
  function updateSvmDemo() {
    const ex = getSvmExample();
    try {
      const dataS = toMatrix(WasmMatrix, ex.points);
      if (svmKernelIndex === 0) {
        const res = WasmSvm.train(dataS, ex.labels);
        const w = res.getWeights().toArray();
        const bias = res.getBias();
        const preds = res.predictAll(dataS);
        const r = { w, bias, preds, pointsS: ex.points, labels: ex.labels };
        byId("out-svm").textContent = "Linear: weights [" + r.w.map((x) => Number(x).toFixed(4)).join(", ") + "], bias " + r.bias.toFixed(4) + "\nPredictions: [" + r.preds.map((x) => Number(x)).join(", ") + "]";
        drawSvmCanvas(r, "linear");
      } else {
        const gamma = ex.gamma || 0.5;
        const res = WasmSvmRbf.train(dataS, ex.labels, gamma);
        const preds = res.predictAll(dataS);
        const r = { preds, pointsS: ex.points, labels: ex.labels };
        const predFn = (p) => res.predict(p);
        byId("out-svm").textContent = "RBF γ=" + gamma + ", n_sv=" + res.getSupportVectors().rows + "\nPredictions: [" + r.preds.map((x) => Number(x)).join(", ") + "]";
        drawSvmCanvas(r, "rbf", predFn);
      }
    } catch (err) {
      byId("out-svm").textContent = "Error: " + (err.message || err);
    }
  }
  bindExampleSelector("svm-kernel", ["Linear", "RBF"], (i) => {
    svmKernelIndex = i;
    svmExampleIndex = 0;
    byId("svm-examples").querySelectorAll("button").forEach((b, j) => b.classList.toggle("active", j === 0));
    updateSvmDemo();
  });
  bindExampleSelector("svm-examples", ["Example 1", "Example 2"], (i) => {
    svmExampleIndex = i;
    updateSvmDemo();
  });
  updateSvmDemo();

  // —— DBSCAN ——
  if (typeof WasmDbscan !== "function") {
    byId("out-dbscan").textContent = needRebuild;
  } else {
    const noiseVal = typeof NOISE_LABEL !== "undefined" && typeof NOISE_LABEL === "function" ? NOISE_LABEL() : 4294967295;
    const DBSCAN_EXAMPLES = [
      // Two arcs that reach into each other: K-means cannot separate them.
      { points: [...arc([0, 0], 2, 0, 0.5, 22), ...arc([2, 0.6], 2, 0.5, 1, 22), [-2, -1.6], [4.4, 2.4], [1, 3]], eps: 0.6, minPts: 3 },
      { points: [...blob([0, 0], 1.6, 18), ...blob([4, 3], 1.6, 18), [4, -1], [0, 4], [2, 1.6]], eps: 0.9, minPts: 3 },
    ];
    const dbscanResults = DBSCAN_EXAMPLES.map(({ points, eps, minPts }) => {
      const db = new WasmDbscan(toMatrix(WasmMatrix, points), eps, minPts);
      return { labelsDb: db.getLabels(), pointsDb: points, nClusters: db.nClusters(), n: points.length, eps, minPts, noiseVal };
    });
    function showDbscan(i) {
      const r = dbscanResults[i];
      byId("out-dbscan").textContent =
        r.n + " points; eps=" + r.eps + ", min_pts=" + r.minPts + "\nlabels: [" + Array.from(r.labelsDb, (l) => (l === r.noiseVal ? "noise" : l)).join(", ") + "]\nn_clusters: " + r.nClusters;
      const scaledDb = scaleToCanvas(r.pointsDb, 320, 280);
      const ctxDb = byId("canvas-dbscan").getContext("2d");
      ctxDb.fillStyle = "#fff";
      ctxDb.fillRect(0, 0, 320, 280);
      for (let j = 0; j < r.n; j++) {
        const isNoise = r.labelsDb[j] === r.noiseVal;
        ctxDb.fillStyle = isNoise ? "#fff" : r.labelsDb[j] === 0 ? "#0d6efd" : "#fd7e14";
        ctxDb.strokeStyle = "#333";
        ctxDb.lineWidth = 1;
        ctxDb.beginPath();
        ctxDb.arc(scaledDb[j][0], scaledDb[j][1], 5, 0, 6.28);
        if (isNoise) ctxDb.stroke();
        else ctxDb.fill();
      }
    }
    bindExampleSelector("dbscan-examples", ["Two arcs", "Two groups"], showDbscan);
    showDbscan(0);
  }
} catch (e) {
  const out = byId("out-kmeans");
  if (out) { out.className = "error"; out.textContent = "Error: " + (e.message || String(e)); }
  showError((e.message || "").toLowerCase().includes("fetch") || (e.message || "").toLowerCase().includes("import") ? needBuild + "\n\n" : "" + (e.message || String(e)));
}
