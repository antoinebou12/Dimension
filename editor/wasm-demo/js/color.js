// Color picker: a field for saturation and brightness, a bar for the hue, and swatches.
import { clamp, drag, h } from "./dom.js";
import { togglePopover } from "./popover.js";

const SWATCHES = ["#f4f4f2", "#a9b0b8", "#5b626b", "#22262b", "#d94f45", "#ee8b3a", "#edc53f", "#7db84b", "#3aa58c", "#3f8fd6", "#5560c8", "#9058c2", "#cf5a95", "#8a5a3a", "#c9a56b", "#b9d6e8"];

function toHsv(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const v = Math.max(r, g, b), d = v - Math.min(r, g, b);
  const h6 = d === 0 ? 0 : v === r ? ((g - b) / d + 6) % 6 : v === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h6 * 60, v ? d / v : 0, v];
}
function toHex([hue, s, v]) {
  const part = (n) => {
    const k = (n + hue / 60) % 6;
    return Math.round(255 * (v - v * s * clamp(Math.min(k, 4 - k), 0, 1))).toString(16).padStart(2, "0");
  };
  return `#${part(5)}${part(3)}${part(1)}`;
}

export function openColors(anchor, value, onchange, label = "Color") {
  let hsv = toHsv(value);
  const dot = h("i"), knob = h("i");
  const area = h("div", { class: "sv", role: "slider", tabIndex: 0, "aria-label": "Saturation and brightness" }, dot);
  const bar = h("div", { class: "hue", role: "slider", tabIndex: 0, "aria-label": "Hue", "aria-valuemin": "0", "aria-valuemax": "360" }, knob);
  const hex = h("input", { class: "input num", type: "text", maxlength: "7", spellcheck: false, "aria-label": "Hex color" });
  const old = h("button", { type: "button", class: "old", "aria-label": "Back to the old color", tip: "Old color", style: { background: value }, onclick: () => use(toHsv(old.dataset.value)), data: { value } });
  const show = (typing) => {
    const now = toHex(hsv);
    area.style.setProperty("--hue", hsv[0]);
    dot.style.left = `${hsv[1] * 100}%`;
    dot.style.top = `${(1 - hsv[2]) * 100}%`;
    dot.style.background = now;
    knob.style.left = `${(hsv[0] / 360) * 100}%`;
    area.setAttribute("aria-valuetext", now);
    bar.setAttribute("aria-valuenow", Math.round(hsv[0]));
    if (!typing) hex.value = now;
  };
  const use = (next, typing) => {
    hsv = next;
    show(typing);
    onchange(toHex(hsv));
  };
  const follow = (el, at) => el.addEventListener("pointerdown", (event) => {
    const box = el.getBoundingClientRect();
    const put = (e) => use(at(clamp((e.clientX - box.left) / box.width, 0, 1), clamp((e.clientY - box.top) / box.height, 0, 1)));
    put(event);
    drag(event, { move: (_x, _y, e) => put(e) });
  });
  follow(area, (x, y) => [hsv[0], x, 1 - y]);
  follow(bar, (x) => [Math.min(359.9, x * 360), hsv[1], hsv[2]]);
  const keys = (el, by) => el.addEventListener("keydown", (event) => {
    const d = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[event.key];
    if (!d) return;
    event.preventDefault();
    use(by(...d));
  });
  keys(area, (x, y) => [hsv[0], clamp(hsv[1] + x * 0.03, 0, 1), clamp(hsv[2] + y * 0.03, 0, 1)]);
  keys(bar, (x, y) => [(hsv[0] + (x + y) * 4 + 360) % 360, hsv[1], hsv[2]]);
  hex.addEventListener("input", () => {
    const typed = hex.value.trim().replace(/^#?/, "#").toLowerCase();
    if (/^#[0-9a-f]{6}$/.test(typed)) use(toHsv(typed), true);
  });
  show();
  return togglePopover(anchor, h("div", { class: "picker" }, area, bar, h("div", { class: "row" }, old, hex),
    h("div", { class: "swatches" }, SWATCHES.map((c) => h("button", { type: "button", "aria-label": `Color ${c}`, style: { background: c }, onclick: () => use(toHsv(c)) })))),
  { label, side: "left", gap: 8, className: "pop-color", focus: false });
}
