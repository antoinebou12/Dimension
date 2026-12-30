// Shared DOM, icon, control, share-link, and file-download helpers for Dimension Studio.
// Zero external dependencies.

export function encodeShare(json) {
  const bytes = new TextEncoder().encode(json);
  let binary = "";
  for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function decodeShare(encoded) {
  const padded = encoded.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(encoded.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return new TextDecoder().decode(bytes);
}

export function el(tag, attrs = {}, ...children) {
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

export function iconStroke(kind, hex) {
  if (kind === "light") return "#d97706";
  if (kind === "camera") return "#0891b2";
  return hex || "#6366f1";
}

export function svgIcon(kind, color = "#6366f1") {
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

export function sliderControl({ label, value, min, max, step, format = (v) => v.toFixed(2), onInput }) {
  const readout = el("strong", { text: format(value) });
  const input = el("input", { type: "range", min, max, step, value, "aria-label": label });
  input.addEventListener("input", () => {
    const v = Number.parseFloat(input.value);
    readout.textContent = format(v);
    onInput(v);
  });
  return el("div", { class: "slider-row" }, el("div", { class: "slider-head" }, el("span", { text: label }), readout), input);
}

export function vec3Control(label, values, step, onChange) {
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

export function downloadText(filename, content, mime = "application/json") {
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
