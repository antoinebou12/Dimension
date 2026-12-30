// A small sparse matrix with its CSR arrays.
import { initLib, showError, needHttp, needBuild, drawSparseCSRDiagram } from "../shared.js";

if (window.location.protocol === "file:") {
  showError(needHttp);
} else {
  try {
    await initLib();
    const SPARSE_TRIPLETS = [[0, 0, 1], [0, 2, 2], [1, 1, 3], [2, 0, 4]];
    const drawSmall = () => drawSparseCSRDiagram("canvas-sparse-csr", 560, 260, 3, 3, SPARSE_TRIPLETS);
    drawSmall();
    new MutationObserver(drawSmall).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  } catch (e) {
    const msg = (e.message || "").toLowerCase();
    showError((msg.includes("fetch") || msg.includes("import") ? needBuild + "\n\n" : "") + (e.message || String(e)));
  }
}
