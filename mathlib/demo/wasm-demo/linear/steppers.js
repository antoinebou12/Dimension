// Interactive step-by-step walkthroughs for matrices and solving equations.
// Attached progressively onto mathlib/demo/wasm-demo/linear/ without altering existing IDs.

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

function fmt(n, d = 2) {
  if (!Number.isFinite(n)) return "0";
  const rounded = Math.abs(n) < 1e-8 ? 0 : n;
  return Number.isInteger(rounded) ? String(rounded) : rounded.toFixed(d);
}

function createStepperCard(title, steps, renderBody, options = {}) {
  let idx = 0;
  let timer = 0;
  const counter = el("span", { class: "stepper-count" });
  const heading = el("strong", { class: "stepper-step-title" });
  const caption = el("p", { class: "stepper-caption" });
  const body = el("div", { class: "stepper-body" });
  const playBtn = el("button", { type: "button", class: "stepper-btn", text: "Play" });
  const prevBtn = el("button", { type: "button", class: "stepper-btn", text: "Back" });
  const nextBtn = el("button", { type: "button", class: "stepper-btn stepper-btn-primary", text: "Next" });
  const resetBtn = el("button", { type: "button", class: "stepper-btn", text: "Reset" });

  function stop() {
    if (timer) { clearInterval(timer); timer = 0; }
    playBtn.textContent = "Play";
  }

  function show(nextIdx) {
    idx = Math.max(0, Math.min(steps.length - 1, nextIdx));
    const step = steps[idx];
    counter.textContent = `Step ${idx + 1} / ${steps.length}`;
    heading.textContent = step.title;
    caption.textContent = step.caption;
    prevBtn.disabled = idx === 0;
    nextBtn.disabled = idx === steps.length - 1;
    body.innerHTML = "";
    renderBody(body, step, idx);
  }

  prevBtn.addEventListener("click", () => { stop(); show(idx - 1); });
  nextBtn.addEventListener("click", () => { stop(); show(idx + 1); });
  resetBtn.addEventListener("click", () => { stop(); show(0); });
  playBtn.addEventListener("click", () => {
    if (timer) { stop(); return; }
    playBtn.textContent = "Pause";
    timer = setInterval(() => {
      if (idx + 1 >= steps.length) stop();
      else show(idx + 1);
    }, options.intervalMs ?? 1200);
  });

  const card = el(
    "div",
    { class: "stepper-card", "data-stepper": options.id || "" },
    el("div", { class: "stepper-head" },
      el("span", { class: "stepper-badge", text: title }),
      counter,
      el("div", { class: "stepper-controls" }, prevBtn, playBtn, nextBtn, resetBtn),
    ),
    heading,
    body,
    caption,
  );
  show(0);
  return card;
}

function matrixTable(rows, label, highlightFn) {
  const table = el("table", { class: "step-mat" });
  for (let r = 0; r < rows.length; r++) {
    const tr = el("tr");
    for (let c = 0; c < rows[r].length; c++) {
      const cls = highlightFn ? highlightFn(r, c) : "";
      tr.append(el("td", { class: cls, text: fmt(rows[r][c], 2) }));
    }
    table.append(tr);
  }
  return el("div", { class: "step-mat-wrap" }, el("span", { class: "step-mat-label", text: label }), table);
}

// 1. Matrix Multiply step-by-step (#sec-matrix)
function mountMatrixMultiplyStepper() {
  const section = document.getElementById("sec-matrix");
  if (!section) return;
  const A = [[1, 2], [3, 1], [0, 4]];
  const B = [[2, -1], [1, 3]];
  const C = A.map((row) => [0, 1].map((j) => row[0] * B[0][j] + row[1] * B[1][j]));
  const steps = [];
  for (let i = 0; i < A.length; i++) {
    for (let j = 0; j < B[0].length; j++) {
      steps.push({
        i,
        j,
        title: `Compute output entry C[${i},${j}]`,
        caption: `Row ${i} of A dot column ${j} of B: (${A[i][0]} * ${B[0][j]}) + (${A[i][1]} * ${B[1][j]}) = ${C[i][j]}.`,
      });
    }
  }
  const card = createStepperCard("Step-by-step: A * B", steps, (body, st) => {
    const row = el("div", { class: "step-mat-row" },
      matrixTable(A, "A (3x2)", (r) => (r === st.i ? "hl-blue" : "")),
      el("span", { class: "step-op", text: "x" }),
      matrixTable(B, "B (2x2)", (_, c) => (c === st.j ? "hl-orange" : "")),
      el("span", { class: "step-op", text: "=" }),
      matrixTable(
        C.map((line, r) => line.map((val, c) => (r < st.i || (r === st.i && c <= st.j) ? val : 0))),
        "C (3x2)",
        (r, c) => (r === st.i && c === st.j ? "hl-green" : (r < st.i || (r === st.i && c < st.j) ? "hl-done" : "hl-dim")),
      ),
    );
    body.append(row);
  }, { id: "matmul" });
  section.append(card);
}

// 2. Matrix x Vector step-by-step (#sec-matrix-vector)
function mountMatVecStepper() {
  const section = document.getElementById("sec-matrix-vector");
  if (!section) return;
  const A = [[2, -1], [1, 3]];
  const v = [3, 2];
  const steps = [
    {
      mode: "col0",
      title: "Scale column 0 of A by v[0] = 3",
      caption: `Take the first column [2, 1] and multiply by 3 to get [6, 3].`,
    },
    {
      mode: "col1",
      title: "Scale column 1 of A by v[1] = 2",
      caption: `Take the second column [-1, 3] and multiply by 2 to get [-2, 6].`,
    },
    {
      mode: "sum",
      title: "Sum the scaled columns to get y = A * v",
      caption: `[6, 3] + [-2, 6] = [4, 9]. Every matrix-vector product is a weighted sum of columns!`,
    },
  ];
  const card = createStepperCard("Step-by-step: A * v", steps, (body, st) => {
    const col0 = [A[0][0] * v[0], A[1][0] * v[0]];
    const col1 = [A[0][1] * v[1], A[1][1] * v[1]];
    const y = [col0[0] + col1[0], col0[1] + col1[1]];
    body.append(el("div", { class: "step-mat-row" },
      matrixTable(A, "A", (_, c) => (st.mode === "col0" && c === 0 ? "hl-blue" : st.mode === "col1" && c === 1 ? "hl-orange" : st.mode === "sum" ? "hl-done" : "")),
      el("span", { class: "step-op", text: "x" }),
      matrixTable([[v[0]], [v[1]]], "v", (r) => (st.mode === "col0" && r === 0 ? "hl-blue" : st.mode === "col1" && r === 1 ? "hl-orange" : "hl-done")),
      el("span", { class: "step-op", text: "=" }),
      matrixTable(
        [[st.mode === "col0" ? col0[0] : st.mode === "col1" ? col1[0] : y[0]], [st.mode === "col0" ? col0[1] : st.mode === "col1" ? col1[1] : y[1]]],
        st.mode === "sum" ? "y = Ax" : "term",
        () => (st.mode === "sum" ? "hl-green" : st.mode === "col0" ? "hl-blue" : "hl-orange"),
      ),
    ));
  }, { id: "matvec" });
  section.append(card);
}

// 3. Gaussian Elimination & LU step-by-step (#sec-lu)
function mountLuStepper() {
  const section = document.getElementById("sec-lu");
  if (!section) return;
  const steps = [
    {
      title: "Start with A, identity L, and right-hand side b",
      caption: "Goal: eliminate below each diagonal pivot to turn A into upper-triangular U while saving multipliers inside L.",
      L: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
      U: [[2, 1, 1], [4, 3, 3], [8, 7, 9]],
      b: [4, 10, 24],
      hlU: (r, c) => (r === 0 && c === 0 ? "hl-blue" : ""),
      hlL: () => "",
    },
    {
      title: "Eliminate row 1 using multiplier m = 4 / 2 = 2",
      caption: "R1 <- R1 - 2 * R0 zeroes U[1,0] and records m = 2 in L[1,0].",
      L: [[1, 0, 0], [2, 1, 0], [0, 0, 1]],
      U: [[2, 1, 1], [0, 1, 1], [8, 7, 9]],
      b: [4, 2, 24],
      hlU: (r, c) => (r === 1 ? "hl-orange" : r === 0 && c === 0 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 1 && c === 0 ? "hl-green" : ""),
    },
    {
      title: "Eliminate row 2 using multiplier m = 8 / 2 = 4",
      caption: "R2 <- R2 - 4 * R0 zeroes U[2,0] and records m = 4 in L[2,0].",
      L: [[1, 0, 0], [2, 1, 0], [4, 0, 1]],
      U: [[2, 1, 1], [0, 1, 1], [0, 3, 5]],
      b: [4, 2, 8],
      hlU: (r, c) => (r === 2 ? "hl-orange" : r === 0 && c === 0 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 2 && c === 0 ? "hl-green" : ""),
    },
    {
      title: "Eliminate U[2,1] using multiplier m = 3 / 1 = 3",
      caption: "R2 <- R2 - 3 * R1 finishes factorization A = L * U and forward solve Ly = b gives y = [4, 2, 2].",
      L: [[1, 0, 0], [2, 1, 0], [4, 3, 1]],
      U: [[2, 1, 1], [0, 1, 1], [0, 0, 2]],
      b: [4, 2, 2],
      hlU: (r, c) => (r === 2 && c >= 1 ? "hl-green" : r === 1 && c === 1 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 2 && c === 1 ? "hl-green" : ""),
    },
    {
      title: "Back-substitute U * x = y from bottom to top",
      caption: "x2 = 2/2 = 1;  x1 = (2 - 1*1)/1 = 1;  x0 = (4 - 1*1 - 1*1)/2 = 1. Solution: x = [1, 1, 1]!",
      L: [[1, 0, 0], [2, 1, 0], [4, 3, 1]],
      U: [[2, 1, 1], [0, 1, 1], [0, 0, 2]],
      b: [1, 1, 1],
      hlU: (r, c) => (r === c ? "hl-green" : ""),
      hlL: () => "hl-done",
    },
  ];
  const card = createStepperCard("Step-by-step: Gaussian Elimination & LU", steps, (body, st, idx) => {
    body.append(el("div", { class: "step-mat-row" },
      matrixTable(st.L, "L (multipliers)", st.hlL),
      matrixTable(st.U, "U (upper)", st.hlU),
      matrixTable(st.b.map((v) => [v]), idx === 4 ? "x (solution)" : "y (forward)", () => (idx === 4 ? "hl-green" : "hl-blue")),
    ));
  }, { id: "lu" });
  section.append(card);
}

// 4. Cholesky step-by-step (#sec-cholesky)
function mountCholeskyStepper() {
  const section = document.getElementById("sec-cholesky");
  if (!section) return;
  const A = [[4, 2, -2], [2, 10, 4], [-2, 4, 9]];
  const steps = [
    {
      title: "Compute L[0,0] = sqrt(A[0,0])",
      caption: "L[0,0] = sqrt(4) = 2. Diagonal entries take the square root of what remains after subtracting earlier squares.",
      L: [[2, 0, 0], [0, 0, 0], [0, 0, 0]],
      hlA: (r, c) => (r === 0 && c === 0 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 0 && c === 0 ? "hl-green" : ""),
    },
    {
      title: "Fill column 0: L[1,0] and L[2,0]",
      caption: "L[1,0] = A[1,0] / L[0,0] = 2 / 2 = 1;  L[2,0] = -2 / 2 = -1.",
      L: [[2, 0, 0], [1, 0, 0], [-1, 0, 0]],
      hlA: (r, c) => (c === 0 && r > 0 ? "hl-blue" : ""),
      hlL: (r, c) => (c === 0 && r > 0 ? "hl-green" : ""),
    },
    {
      title: "Compute L[1,1] = sqrt(A[1,1] - L[1,0]^2)",
      caption: "L[1,1] = sqrt(10 - 1^2) = sqrt(9) = 3.",
      L: [[2, 0, 0], [1, 3, 0], [-1, 0, 0]],
      hlA: (r, c) => (r === 1 && c === 1 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 1 && c === 1 ? "hl-green" : r === 1 && c === 0 ? "hl-orange" : ""),
    },
    {
      title: "Compute L[2,1] = (A[2,1] - L[2,0]*L[1,0]) / L[1,1]",
      caption: "L[2,1] = (4 - (-1)*1) / 3 = 5 / 3 = 1.67.",
      L: [[2, 0, 0], [1, 3, 0], [-1, 1.67, 0]],
      hlA: (r, c) => (r === 2 && c === 1 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 2 && c === 1 ? "hl-green" : c === 0 && r > 0 ? "hl-orange" : ""),
    },
    {
      title: "Finish L[2,2] = sqrt(A[2,2] - L[2,0]^2 - L[2,1]^2)",
      caption: "L[2,2] = sqrt(9 - 1 - 2.78) = 2.29. Now A = L * L^T at half the cost of LU!",
      L: [[2, 0, 0], [1, 3, 0], [-1, 1.67, 2.29]],
      hlA: (r, c) => (r === 2 && c === 2 ? "hl-blue" : ""),
      hlL: (r, c) => (r === 2 && c === 2 ? "hl-green" : r === 2 && c < 2 ? "hl-orange" : ""),
    },
  ];
  const card = createStepperCard("Step-by-step: Cholesky (A = L L^T)", steps, (body, st) => {
    body.append(el("div", { class: "step-mat-row" },
      matrixTable(A, "A (SPD)", st.hlA),
      el("span", { class: "step-op", text: "->" }),
      matrixTable(st.L, "L (lower)", st.hlL),
    ));
  }, { id: "cholesky" });
  section.append(card);
}

// 5. QR Modified Gram-Schmidt with live 2D orthogonalization canvas (#sec-qr)
function mountQrStepper() {
  const section = document.getElementById("sec-qr");
  if (!section) return;
  const a1 = [2.0, 1.0];
  const a2 = [1.0, 2.2];
  const r11 = Math.hypot(a1[0], a1[1]);
  const q1 = [a1[0] / r11, a1[1] / r11];
  const r12 = q1[0] * a2[0] + q1[1] * a2[1];
  const proj = [r12 * q1[0], r12 * q1[1]];
  const v2 = [a2[0] - proj[0], a2[1] - proj[1]];
  const r22 = Math.hypot(v2[0], v2[1]);
  const q2 = [v2[0] / r22, v2[1] / r22];

  const steps = [
    { title: "Start with input columns a1 and a2", caption: "Columns of A are slanted and not unit length. Gram-Schmidt turns them into an orthonormal frame (q1, q2)." },
    { title: "Normalize a1 -> q1", caption: `r11 = ||a1|| = ${fmt(r11)}, so q1 = a1 / r11 = [${fmt(q1[0])}, ${fmt(q1[1])}].` },
    { title: "Project a2 onto q1", caption: `r12 = q1 . a2 = ${fmt(r12)}. The dashed shadow r12 * q1 is the part of a2 already pointing along q1.` },
    { title: "Subtract shadow and normalize -> q2", caption: `v2 = a2 - r12*q1, r22 = ||v2|| = ${fmt(r22)}, q2 = [${fmt(q2[0])}, ${fmt(q2[1])}]. Now q1 . q2 = 0!` },
  ];

  const card = createStepperCard("Step-by-step: Gram-Schmidt QR", steps, (body, _, stepIdx) => {
    const canvas = el("canvas", { class: "step-canvas", width: 380, height: 220, "aria-label": "Gram-Schmidt 2D orthogonalization diagram" });
    const ctx = canvas.getContext("2d");
    const ox = 80;
    const oy = 185;
    const sc = 62;
    const toPx = (v) => [ox + v[0] * sc, oy - v[1] * sc];
    const arrow = (v, color, label, dashed = false, labelDy = -6, labelDx = 6) => {
      const [x, y] = toPx(v);
      ctx.save();
      ctx.strokeStyle = color;
      ctx.fillStyle = color;
      ctx.lineWidth = 2.6;
      if (dashed) ctx.setLineDash([5, 4]);
      ctx.beginPath();
      ctx.moveTo(ox, oy);
      ctx.lineTo(x, y);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.beginPath();
      ctx.arc(x, y, 4, 0, Math.PI * 2);
      ctx.fill();
      ctx.font = "700 12px ui-monospace, monospace";
      ctx.fillText(label, x + labelDx, y + labelDy);
      ctx.restore();
    };
    ctx.strokeStyle = "rgba(128,128,128,0.25)";
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.moveTo(16, oy); ctx.lineTo(364, oy); ctx.moveTo(ox, 16); ctx.lineTo(ox, 204); ctx.stroke();

    arrow(a1, "#64748b", "a1", false, -10, 6);
    arrow(a2, "#f59e0b", "a2", false, -6, 7);
    if (stepIdx >= 1) arrow(q1, "#2563eb", "q1", false, 15, -4);
    if (stepIdx >= 2) {
      arrow(proj, "#9333ea", "proj", true, 16, -8);
      const [px, py] = toPx(proj);
      const [ax, ay] = toPx(a2);
      ctx.save();
      ctx.strokeStyle = "#ec4899";
      ctx.setLineDash([4, 4]);
      ctx.lineWidth = 2;
      ctx.beginPath(); ctx.moveTo(px, py); ctx.lineTo(ax, ay); ctx.stroke();
      ctx.restore();
    }
    if (stepIdx >= 3) arrow(q2, "#059669", "q2");

    body.append(canvas);
  }, { id: "qr" });
  section.append(card);
}

// 6. SVD Geometric Transform step-by-step (#sec-svd)
function mountSvdStepper() {
  const section = document.getElementById("sec-svd");
  if (!section) return;
  const V_T = [[0.8, -0.6], [0.6, 0.8]];
  const SIG = [[1.9, 0], [0, 0.65]];
  const U = [[0.6, -0.8], [0.8, 0.6]];
  const mul2 = (M, p) => [M[0][0] * p[0] + M[0][1] * p[1], M[1][0] * p[0] + M[1][1] * p[1]];

  const steps = [
    { stage: 0, title: "1. Unit circle with basis vectors e1, e2", caption: "Every 2D matrix acts on the unit circle by turning it into an ellipse." },
    { stage: 1, title: "2. Rotate by V^T (align input axes)", caption: "V^T rotates the circle so the principal input directions line up with X and Y." },
    { stage: 2, title: "3. Stretch by Sigma (singular values)", caption: "Scale X by sigma_1 = 1.90 and Y by sigma_2 = 0.65 to form the ellipse." },
    { stage: 3, title: "4. Rotate by U (align output axes)", caption: "U rotates the stretched ellipse into its final position: A = U * Sigma * V^T." },
  ];

  const card = createStepperCard("Step-by-step: Geometric SVD (U * Sigma * V^T)", steps, (body, st) => {
    const canvas = el("canvas", { class: "step-canvas", width: 380, height: 220, "aria-label": "Geometric SVD transformation of the unit circle" });
    const ctx = canvas.getContext("2d");
    const cx = 190;
    const cy = 112;
    const sc = 44;
    const apply = (p) => {
      let q = p;
      if (st.stage >= 1) q = mul2(V_T, q);
      if (st.stage >= 2) q = mul2(SIG, q);
      if (st.stage >= 3) q = mul2(U, q);
      return [cx + q[0] * sc, cy - q[1] * sc];
    };
    ctx.strokeStyle = "rgba(128,128,128,0.22)";
    ctx.beginPath(); ctx.moveTo(20, cy); ctx.lineTo(360, cy); ctx.moveTo(cx, 12); ctx.lineTo(cx, 208); ctx.stroke();

    ctx.strokeStyle = "#2563eb";
    ctx.fillStyle = "rgba(37, 99, 235, 0.14)";
    ctx.lineWidth = 2.4;
    ctx.beginPath();
    for (let k = 0; k <= 64; k++) {
      const a = (k / 64) * Math.PI * 2;
      const [x, y] = apply([Math.cos(a), Math.sin(a)]);
      if (k === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.closePath();
    ctx.fill();
    ctx.stroke();

    const drawVec = (p, color, label) => {
      const [x, y] = apply(p);
      ctx.strokeStyle = color;
      ctx.fillStyle = color;
      ctx.lineWidth = 2.6;
      ctx.beginPath(); ctx.moveTo(cx, cy); ctx.lineTo(x, y); ctx.stroke();
      ctx.beginPath(); ctx.arc(x, y, 4, 0, Math.PI * 2); ctx.fill();
      ctx.font = "700 12px ui-monospace, monospace";
      ctx.fillText(label, x + 6, y - 5);
    };
    drawVec([1, 0], "#ef4444", "e1");
    drawVec([0, 1], "#059669", "e2");
    body.append(canvas);
  }, { id: "svd" });
  section.append(card);
}

mountMatrixMultiplyStepper();
mountMatVecStepper();
mountLuStepper();
mountCholeskyStepper();
mountQrStepper();
mountSvdStepper();
