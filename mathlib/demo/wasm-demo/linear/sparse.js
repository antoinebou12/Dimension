// Interactive sparse matrix editor, CSR/CSC/COO format switcher, memory/FLOP stats, and SpMV stepper.

function makeMatrix(n, preset) {
  const m = Array.from({ length: n }, () => Array(n).fill(0));
  if (preset === "tridiag") {
    for (let i = 0; i < n; i++) {
      m[i][i] = 4;
      if (i > 0) m[i][i - 1] = -1;
      if (i + 1 < n) m[i][i + 1] = -1;
    }
  } else if (preset === "arrow") {
    for (let i = 0; i < n; i++) {
      m[i][i] = i + 2;
      m[0][i] = i === 0 ? 5 : 1;
      m[i][0] = i === 0 ? 5 : 1;
    }
  } else if (preset === "upper") {
    for (let i = 0; i < n; i++) {
      m[i][i] = 3;
      if (i + 1 < n) m[i][i + 1] = 2;
      if (i === 0 && n >= 4) m[0][n - 1] = -2;
    }
  } else if (preset === "band2d") {
    const stride = n === 8 ? 3 : 2;
    for (let i = 0; i < n; i++) {
      m[i][i] = 4;
      if (i > 0) m[i][i - 1] = -1;
      if (i + 1 < n) m[i][i + 1] = -1;
      if (i >= stride) m[i][i - stride] = -1;
      if (i + stride < n) m[i][i + stride] = -1;
    }
  } else {
    // Classic sparse pattern
    for (let i = 0; i < n; i++) m[i][i] = (i % 3) + 1;
    if (n >= 2) m[0][n - 1] = 2;
    if (n >= 3) m[n - 1][0] = 4;
    if (n >= 4) m[1][n - 2] = -2;
  }
  return m;
}

function toCSR(mat) {
  const n = mat.length;
  const rowPtr = [0];
  const colInd = [];
  const values = [];
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (mat[i][j] !== 0) {
        colInd.push(j);
        values.push(mat[i][j]);
      }
    }
    rowPtr.push(values.length);
  }
  return { rowPtr, colInd, values };
}

function toCSC(mat) {
  const n = mat.length;
  const colPtr = [0];
  const rowInd = [];
  const values = [];
  for (let j = 0; j < n; j++) {
    for (let i = 0; i < n; i++) {
      if (mat[i][j] !== 0) {
        rowInd.push(i);
        values.push(mat[i][j]);
      }
    }
    colPtr.push(values.length);
  }
  return { colPtr, rowInd, values };
}

function toCOO(mat) {
  const n = mat.length;
  const rows = [];
  const cols = [];
  const values = [];
  for (let i = 0; i < n; i++) {
    for (let j = 0; j < n; j++) {
      if (mat[i][j] !== 0) {
        rows.push(i);
        cols.push(j);
        values.push(mat[i][j]);
      }
    }
  }
  return { rows, cols, values };
}

function mountSparseInteractive() {
  const host = document.getElementById("sparse-interactive");
  if (!host) return;

  let size = 6;
  let preset = "tridiag";
  let format = "CSR";
  let mat = makeMatrix(size, preset);
  let xVec = Array.from({ length: size }, (_, i) => i + 1);
  let activeRow = 0;
  let timer = 0;

  const stopPlay = () => {
    if (timer) { clearInterval(timer); timer = 0; }
    const btn = host.querySelector("[data-role='play']");
    if (btn) btn.textContent = "Play SpMV";
  };

  function render() {
    const csr = toCSR(mat);
    const csc = toCSC(mat);
    const coo = toCOO(mat);
    const nnz = csr.values.length;
    const total = size * size;
    const sparsity = (1 - nnz / total) * 100;
    const denseBytes = total * 8;
    const sparseBytes = format === "CSR"
      ? (size + 1) * 4 + nnz * 4 + nnz * 8
      : format === "CSC"
        ? (size + 1) * 4 + nnz * 4 + nnz * 8
        : nnz * (4 + 4 + 8);
    const rowStart = csr.rowPtr[activeRow];
    const rowEnd = csr.rowPtr[activeRow + 1];
    const yVec = Array.from({ length: size }, (_, r) => {
      let s = 0;
      for (let k = csr.rowPtr[r]; k < csr.rowPtr[r + 1]; k++) s += csr.values[k] * xVec[csr.colInd[k]];
      return s;
    });
    const terms = [];
    for (let k = rowStart; k < rowEnd; k++) {
      const c = csr.colInd[k];
      terms.push(`${csr.values[k]}·${xVec[c]}`);
    }

    const arrayRow = (label, arr, hlStart = -1, hlEnd = -1) =>
      `<div style="margin:0.35rem 0;display:flex;align-items:center;gap:0.4rem;flex-wrap:wrap;">` +
      `<code style="min-width:74px;font-weight:600;">${label}</code>` +
      arr.map((v, i) => {
        const active = i >= hlStart && i < hlEnd;
        const bg = active ? "rgba(13,110,253,0.18)" : "var(--bg)";
        const border = active ? "var(--accent0)" : "var(--border)";
        return `<span style="display:inline-block;min-width:28px;text-align:center;padding:2px 6px;border:1px solid ${border};border-radius:4px;background:${bg};font-family:monospace;font-size:0.85rem;">${v}</span>`;
      }).join("") +
      `</div>`;

    const FMT_LABELS = { CSR: "CSR", CSC: "CSC", COO: "COO" };
    const safeFormat = FMT_LABELS[format] ?? "CSR";
    let formatHtml = "";
    if (safeFormat === "CSR") {
      formatHtml =
        arrayRow("row_ptr", csr.rowPtr, activeRow, activeRow + 2) +
        arrayRow("col_ind", csr.colInd, rowStart, rowEnd) +
        arrayRow("values", csr.values, rowStart, rowEnd);
    } else if (safeFormat === "CSC") {
      formatHtml =
        arrayRow("col_ptr", csc.colPtr) +
        arrayRow("row_ind", csc.rowInd) +
        arrayRow("values", csc.values);
    } else {
      formatHtml =
        arrayRow("rows", coo.rows) +
        arrayRow("cols", coo.cols) +
        arrayRow("values", coo.values);
    }

    const activeCols = new Set(csr.colInd.slice(rowStart, rowEnd));
    const gridHtml = mat.map((row, r) =>
      `<tr>` + row.map((val, c) => {
        const isActiveRow = r === activeRow;
        const isHit = isActiveRow && activeCols.has(c);
        const bg = isHit
          ? "rgba(13,110,253,0.22)"
          : isActiveRow
            ? "rgba(13,110,253,0.08)"
            : val === 0
              ? "var(--bg)"
              : "rgba(253,126,20,0.14)";
        const border = isHit ? "var(--accent0)" : "var(--border)";
        const color = val === 0 ? "var(--muted)" : "var(--text)";
        return `<td style="padding:0;"><button type="button" data-r="${r}" data-c="${c}" title="Click to cycle value at (${r}, ${c})" style="width:40px;height:34px;border:1px solid ${border};background:${bg};color:${color};font-family:monospace;font-size:0.88rem;cursor:pointer;font-weight:${val === 0 ? 400 : 600};">${val}</button></td>`;
      }).join("") + `</tr>`
    ).join("");

    host.innerHTML =
      `<div class="panel" style="padding:1rem;margin-top:0.5rem;">` +
      `<div style="display:flex;flex-wrap:wrap;gap:0.5rem;align-items:center;margin-bottom:0.75rem;">` +
      `<label style="font-size:0.88rem;">Dimensions ` +
      `<select data-role="size" style="padding:3px 6px;">` +
      [4, 6, 8].map((n) => `<option value="${n}" ${n === size ? "selected" : ""}>${n}×${n}</option>`).join("") +
      `</select></label>` +
      `<label style="font-size:0.88rem;">Preset ` +
      `<select data-role="preset" style="padding:3px 6px;">` +
      [["tridiag", "Tridiagonal"], ["band2d", "Poisson 2D stencil"], ["arrow", "Arrow"], ["upper", "Upper band"], ["classic", "Sparse classic"]]
        .map(([k, lbl]) => `<option value="${k}" ${k === preset ? "selected" : ""}>${lbl}</option>`).join("") +
      `</select></label>` +
      `<div style="display:inline-flex;gap:4px;">` +
      ["CSR", "CSC", "COO"].map((fmt) =>
        `<button type="button" data-fmt="${fmt}" class="stepper-btn ${fmt === safeFormat ? "stepper-btn-primary" : ""}">${fmt}</button>`
      ).join("") +
      `</div>` +
      `<button type="button" data-role="clear" class="stepper-btn">Clear</button>` +
      `</div>` +

      `<div style="display:flex;flex-wrap:wrap;gap:1.25rem;align-items:flex-start;">` +
      `<div><div style="font-size:0.82rem;color:var(--muted);margin-bottom:4px;">Click cells to edit A (${size}×${size})</div>` +
      `<table style="border-collapse:collapse;"><tbody>${gridHtml}</tbody></table></div>` +
      `<div style="flex:1;min-width:250px;">` +
      `<div style="font-size:0.88rem;margin-bottom:0.5rem;">` +
      `<strong>${nnz}</strong> non-zeros / ${total} entries (<strong>${sparsity.toFixed(1)}%</strong> sparse) · ` +
      `${safeFormat}: <strong>${sparseBytes} B</strong> vs dense ${denseBytes} B · ` +
      `SpMV FLOPs: <strong>${nnz * 2}</strong> vs dense ${total * 2}` +
      `</div>` +
      formatHtml +
      `<div style="margin-top:0.85rem;padding:0.65rem;border:1px solid var(--border);border-radius:6px;background:var(--bg);">` +
      `<div style="display:flex;gap:0.4rem;align-items:center;flex-wrap:wrap;margin-bottom:0.4rem;">` +
      `<strong style="font-size:0.88rem;">SpMV row ${activeRow}:</strong>` +
      `<button type="button" data-role="prev" class="stepper-btn" ${activeRow === 0 ? "disabled" : ""}>Back</button>` +
      `<button type="button" data-role="play" class="stepper-btn">${timer ? "Pause" : "Play SpMV"}</button>` +
      `<button type="button" data-role="next" class="stepper-btn stepper-btn-primary" ${activeRow >= size - 1 ? "disabled" : ""}>Next</button>` +
      `<button type="button" data-role="reset" class="stepper-btn">Reset</button>` +
      `</div>` +
      `<div style="font-family:monospace;font-size:0.86rem;">` +
      `x = [${xVec.join(", ")}]<br>` +
      `y[${activeRow}] = ${terms.length ? terms.join(" + ") : "0"} = <strong>${yVec[activeRow]}</strong><br>` +
      `y = [${yVec.map((v, i) => (i === activeRow ? `<strong>${v}</strong>` : v)).join(", ")}]` +
      `</div></div></div></div></div>`;

    host.querySelector("[data-role='size']").addEventListener("change", (e) => {
      stopPlay();
      size = Number(e.target.value);
      mat = makeMatrix(size, preset);
      xVec = Array.from({ length: size }, (_, i) => i + 1);
      activeRow = 0;
      render();
    });
    host.querySelector("[data-role='preset']").addEventListener("change", (e) => {
      stopPlay();
      preset = e.target.value;
      mat = makeMatrix(size, preset);
      activeRow = 0;
      render();
    });
    host.querySelectorAll("[data-fmt]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const picked = btn.getAttribute("data-fmt");
        if (picked === "CSR" || picked === "CSC" || picked === "COO") {
          format = picked;
          render();
        }
      });
    });
    host.querySelector("[data-role='clear']").addEventListener("click", () => {
      stopPlay();
      mat = Array.from({ length: size }, () => Array(size).fill(0));
      activeRow = 0;
      render();
    });
    host.querySelectorAll("button[data-r]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const r = Number(btn.getAttribute("data-r"));
        const c = Number(btn.getAttribute("data-c"));
        const cycle = [0, 1, 2, 4, -1];
        const idx = cycle.indexOf(mat[r][c]);
        mat[r][c] = cycle[(idx + 1) % cycle.length];
        activeRow = r;
        render();
      });
    });
    host.querySelector("[data-role='prev']").addEventListener("click", () => {
      stopPlay();
      activeRow = Math.max(0, activeRow - 1);
      render();
    });
    host.querySelector("[data-role='next']").addEventListener("click", () => {
      stopPlay();
      activeRow = Math.min(size - 1, activeRow + 1);
      render();
    });
    host.querySelector("[data-role='reset']").addEventListener("click", () => {
      stopPlay();
      activeRow = 0;
      render();
    });
    host.querySelector("[data-role='play']").addEventListener("click", () => {
      if (timer) { stopPlay(); return; }
      timer = setInterval(() => {
        activeRow = (activeRow + 1) % size;
        render();
      }, 950);
      render();
    });
  }

  render();
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mountSparseInteractive);
else mountSparseInteractive();

function mountSparseBench() {
  const section = document.getElementById("sec-sparse");
  if (!section) return;
  const VALID_N = [256, 512, 1024];
  const VALID_SP = [85, 95, 99];
  let benchN = 512;
  let benchSp = 95;

  const panel = document.createElement("div");
  panel.className = "panel";
  panel.style.cssText = "padding:0.9rem;margin-top:0.85rem;";
  const row = document.createElement("div");
  row.style.cssText = "display:flex;flex-wrap:wrap;gap:0.6rem;align-items:center;margin-bottom:0.5rem;";
  const title = document.createElement("strong");
  title.textContent = "Dense vs CSR SpMV benchmark";

  const lblN = document.createElement("label");
  lblN.style.fontSize = "0.88rem";
  lblN.textContent = "N ";
  const selN = document.createElement("select");
  for (const n of VALID_N) {
    const o = document.createElement("option");
    o.value = String(n);
    o.textContent = `${n}x${n}`;
    if (n === benchN) o.selected = true;
    selN.appendChild(o);
  }
  lblN.appendChild(selN);

  const lblS = document.createElement("label");
  lblS.style.fontSize = "0.88rem";
  lblS.textContent = "Sparsity ";
  const selS = document.createElement("select");
  for (const sp of VALID_SP) {
    const o = document.createElement("option");
    o.value = String(sp);
    o.textContent = `${sp}% zeros`;
    if (sp === benchSp) o.selected = true;
    selS.appendChild(o);
  }
  lblS.appendChild(selS);

  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "stepper-btn stepper-btn-primary";
  btn.textContent = "Benchmark SpMV";
  row.append(title, lblN, lblS, btn);

  const out = document.createElement("pre");
  out.id = "out-sparse-bench";
  out.style.cssText = "margin:0;font-size:0.83rem;white-space:pre-wrap;";
  panel.append(row, out);

  const host = document.getElementById("sparse-interactive");
  if (host) host.insertAdjacentElement("afterend", panel);
  else section.appendChild(panel);

  function run() {
    const n = VALID_N.includes(benchN) ? benchN : 512;
    const sp = VALID_SP.includes(benchSp) ? benchSp : 95;
    const targetPerRow = Math.max(1, Math.round(n * (1 - sp / 100)));
    const dense = new Float64Array(n * n);
    const rowPtr = new Int32Array(n + 1);
    const colList = [];
    const valList = [];
    for (let i = 0; i < n; i++) {
      rowPtr[i] = valList.length;
      const stride = Math.max(1, Math.floor(n / targetPerRow));
      for (let k = 0; k < targetPerRow; k++) {
        const j = (i + k * stride) % n;
        const v = (k === 0 ? 4 : -1) + ((i + k) % 3) * 0.1;
        dense[i * n + j] = v;
        colList.push(j);
        valList.push(v);
      }
    }
    rowPtr[n] = valList.length;
    const colInd = Int32Array.from(colList);
    const values = Float64Array.from(valList);
    const x = new Float64Array(n);
    const yDense = new Float64Array(n);
    const yCsr = new Float64Array(n);
    for (let i = 0; i < n; i++) x[i] = 1 + (i % 7) * 0.25;

    const reps = 9;
    const tDense = [];
    const tCsr = [];
    for (let r = 0; r < reps; r++) {
      let t0 = performance.now();
      for (let i = 0; i < n; i++) {
        let s = 0;
        const off = i * n;
        for (let j = 0; j < n; j++) s += dense[off + j] * x[j];
        yDense[i] = s;
      }
      tDense.push(performance.now() - t0);

      t0 = performance.now();
      for (let i = 0; i < n; i++) {
        let s = 0;
        for (let k = rowPtr[i]; k < rowPtr[i + 1]; k++) s += values[k] * x[colInd[k]];
        yCsr[i] = s;
      }
      tCsr.push(performance.now() - t0);
    }

    tDense.sort((a, b) => a - b);
    tCsr.sort((a, b) => a - b);
    const dMs = tDense[Math.floor(reps / 2)];
    const cMs = tCsr[Math.floor(reps / 2)];
    const nnz = values.length;
    const denseBytes = n * n * 8;
    const csrBytes = (n + 1) * 4 + nnz * 4 + nnz * 8;
    out.textContent =
      `N=${n}x${n}, nnz=${nnz.toLocaleString()} (${((1 - nnz / (n * n)) * 100).toFixed(2)}% sparse)\n` +
      `Memory: Dense ${(denseBytes / 1024).toFixed(1)} KB  vs  CSR ${(csrBytes / 1024).toFixed(1)} KB (${(denseBytes / csrBytes).toFixed(1)}x smaller)\n` +
      `Time:   Dense ${dMs.toFixed(3)} ms  vs  CSR ${cMs.toFixed(3)} ms (${(dMs / Math.max(cMs, 1e-4)).toFixed(1)}x faster)`;
  }

  selN.addEventListener("change", () => {
    const p = Number(selN.value);
    benchN = VALID_N.includes(p) ? p : 512;
    run();
  });
  selS.addEventListener("change", () => {
    const p = Number(selS.value);
    benchSp = VALID_SP.includes(p) ? p : 95;
    run();
  });
  btn.addEventListener("click", run);
  run();
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mountSparseBench);
else mountSparseBench();
