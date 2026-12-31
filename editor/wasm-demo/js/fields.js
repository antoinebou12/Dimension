// One control per type of field. A control is `{el, update(field)}`, and never touches what somebody is typing.
import { clamp, drag, format, h, setAttr, setText } from "./dom.js";
import { icon } from "./icons.js";
import { openColors } from "./color.js";
import { act, isChosen, setField, state } from "./bridge.js";
import { COLLIDES, setCollision } from "./collision.js";
import { togglePopover } from "./popover.js";
import { sphere } from "./spheres.js";
import { textureField } from "./textures.js";

const AXES = ["x", "y", "z", "w"];
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Number to type into, or to drag sideways. */
export function numberInput({ value, min = -Infinity, max = Infinity, step = 0.01, label, axis, onchange }) {
  let current = value;
  const input = h("input", { class: "num", type: "text", inputmode: "decimal", spellcheck: false, autocomplete: "off", role: "spinbutton", "aria-label": label });
  const el = h("label", { class: `number ${axis ? `axis ${axis}` : ""}` }, axis && h("b", { text: axis.toUpperCase(), "aria-hidden": "true" }), input);
  const show = () => {
    if (document.activeElement !== input) input.value = format(current, step);
    setAttr(input, "aria-valuenow", current);
  };
  const send = (next) => {
    const fixed = Number(clamp(next, min, max).toFixed(6));
    if (!Number.isFinite(fixed) || fixed === current) return;
    current = fixed;
    onchange(fixed);
  };
  const commit = () => {
    const typed = Number(input.value.trim().replace(",", "."));
    if (input.value.trim() !== "" && Number.isFinite(typed) && format(typed, step) !== format(current, step)) send(typed);
  };
  input.addEventListener("focus", () => { input.value = String(Number(current.toFixed(6))); input.select(); });
  input.addEventListener("blur", () => { commit(); input.value = format(current, step); });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") { commit(); input.value = String(current); input.select(); }
    else if (event.key === "Escape") { input.value = String(current); input.blur(); event.stopPropagation(); }
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      const by = step * (event.shiftKey ? 10 : event.altKey ? 0.1 : 1) * (event.key === "ArrowUp" ? 1 : -1);
      send(current + by);
      input.value = String(current);
    } else return;
    event.preventDefault();
  });
  el.addEventListener("pointerdown", (event) => {
    if (document.activeElement === input || event.button !== 0) return;
    event.preventDefault();
    const from = current;
    let moved = false;
    drag(event, {
      cursor: "ew-resize",
      move: (dx, _, e) => {
        if (!moved && Math.abs(dx) < 3) return;
        moved = true;
        el.classList.add("scrub");
        const speed = e.shiftKey ? 5 : e.altKey ? 0.1 : 1;
        send(Math.round((from + dx * step * speed) / step) * step);
        show();
      },
      end: () => { el.classList.remove("scrub"); if (!moved) input.focus(); },
    });
  });
  show();
  return { el, set: (v) => { current = v; show(); } };
}

function slider(field, set) {
  const { min = 0, max = 1, step = 0.01 } = field;
  const range = h("input", { type: "range", min, max, step, "aria-label": field.label });
  const number = numberInput({ value: field.value, min, max, step, label: `${field.label} value`, onchange: (v) => { fill(v); set(v); } });
  const fill = (v) => {
    range.value = v;
    range.style.setProperty("--fill", `${clamp((v - min) / (max - min), 0, 1) * 100}%`);
  };
  range.addEventListener("input", () => { const v = Number(range.value); fill(v); number.set(v); set(v); });
  fill(field.value);
  return { el: h("div", { class: "slider" }, range, number.el), update: (f) => { fill(f.value); number.set(f.value); } };
}

function vector(field, set) {
  let value = [...field.value];
  const parts = value.map((v, i) => numberInput({
    value: v, min: field.min, max: field.max, step: field.step, axis: AXES[i], label: `${field.label} ${AXES[i].toUpperCase()}`,
    onchange: (next) => { value = value.with(i, next); set(value); },
  }));
  return { el: h("div", { class: "vector", role: "group", "aria-label": field.label }, parts.map((p) => p.el)), update: (f) => { value = [...f.value]; parts.forEach((p, i) => p.set(value[i])); } };
}

function toggle(field, set) {
  const el = h("button", { type: "button", class: "switch", role: "switch", "aria-label": field.label, "aria-checked": String(!!field.value), onclick: () => set(el.getAttribute("aria-checked") !== "true") });
  return { el, update: (f) => setAttr(el, "aria-checked", !!f.value) };
}

/** A few options as a row of buttons. `items` is `[{value, label, icon}]`. */
export function segmented({ value, items, label, onchange, icons = false, className = "" }) {
  const buttons = items.map((o) => h("button", { type: "button", role: "radio", "aria-checked": String(o.value === value), tabIndex: o.value === value ? 0 : -1, "aria-label": o.label, tip: icons ? o.label : o.hint, data: { value: o.value }, onclick: () => onchange(o.value) }, o.icon && icon(o.icon, "s"), !icons && o.label));
  const el = h("div", { class: `seg ${className}`, role: "radiogroup", "aria-label": label }, buttons);
  el.addEventListener("keydown", (event) => {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    const at = buttons.indexOf(document.activeElement);
    const next = buttons[(at + by + buttons.length) % buttons.length];
    next.focus();
    next.click();
  });
  const set = (v) => buttons.forEach((b) => { setAttr(b, "aria-checked", b.dataset.value === String(v)); b.tabIndex = b.dataset.value === String(v) ? 0 : -1; });
  return { el, set };
}

/** Popover with a list to choose from. */
export function openList(anchor, { items, value, label, onchange, picture }) {
  const search = items.length > 10 ? h("input", { class: "input", type: "search", placeholder: "Search", "aria-label": `Search ${label}` }) : null;
  const options = items.map((o) => h("button", { type: "button", role: "option", "aria-selected": String(o.value === value), tabIndex: -1, onclick: () => { open.close(); onchange(o.value); } },
    picture?.(o) ?? (o.icon ? icon(o.icon) : null), h("span", {}, o.label, o.hint && h("small", { text: o.hint }))));
  const list = h("div", { class: "listbox", role: "listbox", "aria-label": label }, options);
  const box = h("div", { class: "choices" }, search && h("label", { class: "search" }, icon("search", "s"), search), list);
  search?.addEventListener("input", () => { const q = search.value.toLowerCase(); options.forEach((o) => { o.hidden = !o.textContent.toLowerCase().includes(q); }); });
  box.addEventListener("keydown", (event) => {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const seen = options.filter((o) => !o.hidden);
    if (by) seen[(seen.indexOf(document.activeElement) + by + seen.length) % seen.length]?.focus();
    else if (event.key === "Enter" && document.activeElement === search) seen[0]?.click();
    else return;
    event.preventDefault();
  });
  const open = togglePopover(anchor, box, { label, side: "bottom", gap: 3, className: "pop-list" });
  return open;
}

function choice(field, set) {
  const items = field.options ?? [];
  const icons = items.length > 1 && items.every((o) => o.icon) && new Set(items.map((o) => o.icon)).size === items.length;
  const short = items.length <= 4 && items.reduce((n, o) => n + o.label.length + (o.icon ? 5 : 2), 0) <= 24;
  if (items.length <= 6 && items.length > 1 && (icons || short)) {
    const seg = segmented({ value: field.value, items, label: field.label, icons: icons && !short, onchange: set });
    return { el: seg.el, update: (f) => seg.set(f.value) };
  }
  let current = field;
  const picture = field.path?.endsWith(".shading") ? (o) => sphere(o.value, o.icon) : undefined;
  const text = h("span");
  const el = h("button", { type: "button", class: "select", "aria-haspopup": "listbox", "aria-expanded": "false", "aria-label": field.label, onclick: () => openList(el, { items: current.options, value: current.value, label: field.label, onchange: set, picture }) }, icon("cube", "s"), text, icon("chevron-down", "s"));
  const update = (f) => {
    current = f;
    const option = f.options.find((o) => o.value === f.value);
    setText(text, option?.label ?? f.value ?? "");
    const first = el.firstElementChild;
    if (option?.icon) { if (first.dataset.icon !== option.icon) first.replaceWith(icon(option.icon, "s")); }
    else first.style.display = "none";
  };
  update(field);
  return { el, update };
}

function color(field, set) {
  let value = field.value;
  const swatch = h("i");
  const text = h("span", { class: "num" });
  const el = h("button", { type: "button", class: "swatch", "aria-haspopup": "dialog", "aria-expanded": "false", "aria-label": field.label, onclick: () => openColors(el, value, (v) => { show(v); set(v); }, field.label) }, swatch, text);
  const show = (v) => { value = v; swatch.style.background = v; setText(text, v); };
  show(field.value);
  return { el, update: (f) => show(f.value) };
}

function text(field, set) {
  const el = h("input", { class: "input", type: "text", value: field.value ?? "", "aria-label": field.label, spellcheck: false });
  el.addEventListener("change", () => set(el.value));
  el.addEventListener("keydown", (e) => { if (e.key === "Enter") el.blur(); if (e.key === "Escape") { el.value = field.value; el.blur(); } });
  return { el, update: (f) => { field = f; if (document.activeElement !== el) el.value = f.value ?? ""; } };
}

function info(field) {
  const el = h("output", { class: "info num", text: field.value ?? "" });
  return { el, update: (f) => setText(el, f.value ?? "") };
}

const TYPES = {
  number: (f, set) => { const n = numberInput({ value: f.value, min: f.min, max: f.max, step: f.step, label: f.label, onchange: set }); return { el: n.el, update: (g) => n.set(g.value) }; },
  slider, vector, toggle, choice, color, text, info, texture: textureField,
};

/** With several objects selected, all of them collide or pass through each other. */
const change = (field, value) => (field.path === COLLIDES && state().selection.length > 1 ? setCollision(value) : setField(field, value));

/** Row with a label and a control. `set` is only for places that keep the value themselves. */
export function createField(field, set = (value) => change(field, value)) {
  if (field.type === "button") {
    const preset = field.command?.type === "batch";
    const el = h("button", { type: "button", class: "btn action", tip: field.hint, testid: `action-${field.command?.type ?? field.path}`, onclick: () => act(field.command) }, field.icon && icon(field.icon), field.label);
    const update = (f) => {
      field = f;
      if (preset) setAttr(el, "aria-pressed", isChosen(f.command));
    };
    update(field);
    return { el, update };
  }
  const control = (TYPES[field.type] ?? info)(field, set);
  const back = h("button", { type: "button", class: "back", "aria-label": `Set ${field.label} back`, tip: "Set back", onclick: () => set(field.default) }, icon("reset", "s"));
  const label = h("span", { class: "label", tip: field.hint, ondblclick: () => !back.hidden && set(field.default) },
    field.icon && icon(field.icon, "s"), h("span", { text: field.label }), field.unit && h("small", { text: field.unit }));
  const el = h("div", { class: `field f-${field.type}`, data: { path: field.path }, testid: `field-${field.path}` }, h("div", { class: "head" }, label, back), control.el);
  const update = (f) => {
    field = f;
    control.update(f);
    back.hidden = f.default === undefined || f.default === null || same(f.default, f.value);
  };
  update(field);
  return { el, update };
}

/** Keeps the rows of a list of fields: the same field keeps its element, so typing goes on. */
export function fieldList(host) {
  let rows = new Map();
  return (fields) => {
    const next = new Map();
    for (const field of fields) {
      const key = `${field.id ?? ""}|${field.path}|${field.type}|${field.label}|${field.options?.map((o) => o.value) ?? ""}|${field.min},${field.max}`;
      const row = rows.get(key) ?? createField(field);
      if (rows.has(key)) row.update(field);
      next.set(key, row);
    }
    for (const [key, row] of rows) if (!next.has(key)) row.el.remove();
    rows = next;
    let at = host.firstElementChild;
    for (const { el } of rows.values()) {
      if (el === at) at = at.nextElementSibling;
      else host.insertBefore(el, at);
    }
  };
}
