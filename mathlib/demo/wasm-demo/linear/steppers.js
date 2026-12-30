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

mountMatrixMultiplyStepper();
