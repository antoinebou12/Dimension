import { icon } from "./icons.js";

/** Makes an element. `on…` is a listener, `tip` a tooltip, `keys` its shortcut, `testid` a name for tests. */
export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null) continue;
    if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
    else if (key === "class") el.className = value;
    else if (key === "text") el.textContent = value;
    else if (key === "tip" || key === "keys" || key === "testid") el.dataset[key] = value;
    else if (key === "style") for (const [name, v] of Object.entries(value)) el.style.setProperty(name, v);
    else if (key === "data") Object.assign(el.dataset, value);
    else if (key.startsWith("aria-") || key === "role") el.setAttribute(key, value);
    else if (key in el && typeof value !== "string") el[key] = value;
    else el.setAttribute(key, value);
  }
  el.append(...children.flat().filter((c) => c !== null && c !== undefined && c !== false));
  return el;
}

/** Button that is only an icon. The label is read aloud and shown as a tooltip. */
export function iconButton(name, label, onclick, props = {}) {
  const { class: className = "", small, ...rest } = props;
  return h("button", { type: "button", class: `ib ${small ? "s" : ""} ${className}`.trim(), "aria-label": label, tip: label, onclick, ...rest }, icon(name, small ? "s" : ""));
}

export const $ = (id) => document.getElementById(id);
export const clamp = (v, low, high) => Math.min(high, Math.max(low, v));
export const reducedMotion = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
export const isPhone = () => matchMedia("(max-width: 820px)").matches;

/** These touch the page only if something differs, so that unchanged parts cost nothing. */
export function setText(el, text) {
  const next = String(text);
  if (el.textContent !== next) el.textContent = next;
}
export function setAttr(el, name, value) {
  const next = String(value);
  if (el.getAttribute(name) !== next) el.setAttribute(name, next);
}
export function setIcon(holder, name) {
  const old = holder.querySelector(":scope > .icon");
  if (old && old.dataset.icon !== name) old.replaceWith(icon(name, old.getAttribute("class").replace(/^icon ?/, "")));
}

const whole = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
export const count = (n) => whole.format(n ?? 0);
export function bytes(n) {
  if (!Number.isFinite(n)) return "";
  const step = n < 1024 ? 0 : n < 1024 ** 2 ? 1 : n < 1024 ** 3 ? 2 : 3;
  const value = n / 1024 ** step;
  return `${value.toFixed(step && value < 100 ? 1 : 0)} ${["B", "KB", "MB", "GB"][step]}`;
}
/** A number with as many digits as its step needs. */
export function format(value, step = 0.01) {
  if (!Number.isFinite(value)) return "";
  const digits = step >= 1 ? 0 : clamp(Math.ceil(-Math.log10(step) - 1e-9), 1, 5);
  const text = value.toFixed(digits);
  return Number(text) === 0 ? text.replace("-", "") : text;
}
export const seconds = (s) => `${Math.floor(s / 60)}:${(s % 60).toFixed(2).padStart(5, "0")}`;
export const errorText = (error) => String(error?.message ?? error).replace(/^Error: /, "");

/** Follows the pointer from `pointerdown` until it is let go. */
export function drag(event, { move, end, cursor }) {
  const target = event.currentTarget;
  target.setPointerCapture?.(event.pointerId);
  const root = document.documentElement;
  const old = root.style.cursor;
  if (cursor) root.style.cursor = cursor;
  const start = { x: event.clientX, y: event.clientY };
  const onMove = (e) => move?.(e.clientX - start.x, e.clientY - start.y, e);
  const onEnd = (e) => {
    target.removeEventListener("pointermove", onMove);
    target.removeEventListener("pointerup", onEnd);
    target.removeEventListener("pointercancel", onEnd);
    root.style.cursor = old;
    end?.(e.clientX - start.x, e.clientY - start.y, e);
  };
  target.addEventListener("pointermove", onMove);
  target.addEventListener("pointerup", onEnd);
  target.addEventListener("pointercancel", onEnd);
}

export const debounce = (ms, f) => {
  let timer;
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => f(...args), ms);
  };
};
/** Lets the browser paint before heavy work starts. */
export const painted = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)));

/** Puts RGBA bytes on a canvas. */
export function paint(canvas, rgba, width, height) {
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;
  const pixels = new Uint8ClampedArray(rgba.buffer, rgba.byteOffset, rgba.byteLength);
  canvas.getContext("2d").putImageData(new ImageData(pixels, width, height), 0, 0);
  return canvas;
}

export async function copyText(text) {
  if (!navigator.clipboard) throw new Error("The browser does not let this page copy");
  return navigator.clipboard.writeText(text);
}

export function download(name, data, type = "application/octet-stream") {
  const url = URL.createObjectURL(data instanceof Blob ? data : new Blob([data], { type }));
  const link = h("a", { href: url, download: name });
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
