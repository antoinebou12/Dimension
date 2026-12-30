import { h, iconButton } from "./dom.js";
import { icon } from "./icons.js";

const ICONS = { good: "check", bad: "warning", info: "info" };
let region = null;

/** Short message in the corner. Errors stay longer. Returns a function that closes it. */
export function toast(text, kind = "info", { icon: name, action, ms } = {}) {
  region ??= document.body.appendChild(h("div", { class: "toasts", popover: "manual", role: "region", "aria-label": "Messages" }));
  // Shown again each time, so that it lies above dialogs.
  if (region.matches(":popover-open")) region.hidePopover();
  region.showPopover();
  for (const old of [...region.children]) if (old.dataset.text === text) old.remove();
  let timer;
  const close = () => {
    clearTimeout(timer);
    el.classList.add("gone");
    setTimeout(() => el.remove(), 160);
  };
  const el = h("div", { class: `toast ${kind}`, role: kind === "bad" ? "alert" : "status", testid: "toast", data: { text } },
    name === "spin" ? h("i", { class: "spin" }) : icon(name ?? ICONS[kind]),
    h("span", { text }),
    action && h("button", { type: "button", class: "btn quiet", text: action.label, onclick: () => { close(); action.run(); } }),
    iconButton("close", "Close message", close, { small: true }));
  const life = ms ?? (kind === "bad" ? 8000 : 4000);
  const start = () => { if (life !== Infinity) timer = setTimeout(close, life); };
  el.addEventListener("pointerenter", () => clearTimeout(timer));
  el.addEventListener("pointerleave", start);
  region.append(el);
  while (region.children.length > 4) region.firstChild.remove();
  start();
  return close;
}
