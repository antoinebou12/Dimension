// Things that float: popovers, menus, dialogs and tooltips. They form a stack, and a click outside
// or Escape closes them from the top.
import { clamp, h, iconButton } from "./dom.js";
import { icon } from "./icons.js";

const stack = [];
const EDGE = 8;

const host = () => [...document.querySelectorAll("dialog[open]")].at(-1) ?? document.body;
const rectOf = (anchor) => (anchor instanceof Element ? anchor.getBoundingClientRect() : new DOMRect(anchor.x, anchor.y, anchor.width ?? 0, anchor.height ?? 0));

/** Puts `el` next to `anchor` on the wanted side, or on another side if it does not fit there. */
function place(el, anchor, side, gap) {
  const a = rectOf(anchor);
  const w = el.offsetWidth, ht = el.offsetHeight;
  const W = innerWidth, H = innerHeight;
  const room = { right: W - a.right, left: a.left, bottom: H - a.bottom, top: a.top };
  const needs = { right: w, left: w, bottom: ht, top: ht };
  const opposite = { right: "left", left: "right", bottom: "top", top: "bottom" };
  const fits = (s) => room[s] >= needs[s] + gap + EDGE;
  const order = [side, opposite[side], "right", "left", "bottom", "top"];
  const chosen = order.find(fits) ?? order.reduce((best, s) => (room[s] - needs[s] > room[best] - needs[best] ? s : best));
  const across = chosen === "right" || chosen === "left";
  const x = chosen === "right" ? a.right + gap : chosen === "left" ? a.left - w - gap : a.left;
  const y = chosen === "bottom" ? a.bottom + gap : chosen === "top" ? a.top - ht - gap : a.top;
  el.style.left = `${Math.round(clamp(x, EDGE, Math.max(EDGE, W - w - EDGE)))}px`;
  el.style.top = `${Math.round(clamp(across ? y - 4 : y, EDGE, Math.max(EDGE, H - ht - EDGE)))}px`;
  el.dataset.side = chosen;
}

/** Opens `content` next to `anchor` (an element or a point). Returns `{el, close, place}`. */
export function popover(anchor, content, { side = "bottom", gap = 6, className = "", label, role = "dialog", focus = true, onclose, testid } = {}) {
  const opener = document.activeElement;
  const el = h("div", { class: `pop ${className}`, popover: "manual", role, "aria-label": label, testid, tabIndex: -1 }, content);
  const owner = anchor instanceof Element ? anchor : null;
  const entry = {
    el, owner,
    place: (to = anchor) => place(el, (anchor = to), side, gap),
    close: (back = true) => {
      const at = stack.indexOf(entry);
      if (at < 0) return;
      while (stack.length > at + 1) stack.at(-1).close(false);
      stack.pop();
      const inside = el.contains(document.activeElement);
      watch.disconnect();
      el.remove();
      if (owner?.getAttribute("aria-expanded")) owner.setAttribute("aria-expanded", "false");
      if (back && (inside || document.activeElement === document.body) && opener?.isConnected) opener.focus({ preventScroll: true });
      onclose?.();
    },
  };
  // A popover from inside another one belongs on top of it, any other replaces what is open.
  while (stack.length && !(owner && stack.at(-1).el.contains(owner))) stack.at(-1).close(false);
  stack.push(entry);
  host().append(el);
  el.showPopover();
  owner?.setAttribute("aria-expanded", "true");
  entry.place();
  const watch = new ResizeObserver(() => entry.place());
  watch.observe(el);
  hideTip();
  if (focus) (el.querySelector("[autofocus], [aria-selected='true'], [aria-checked='true']") ?? el.querySelector("input, button, [tabindex='0']") ?? el).focus({ preventScroll: true });
  return entry;
}

/** Opens a popover from a button, or closes it if this button has it open. */
export function togglePopover(owner, ...rest) {
  const open = stack.find((entry) => entry.owner === owner);
  if (open) {
    open.close();
    return null;
  }
  return popover(owner, ...rest);
}

export const closeAll = () => { while (stack.length) stack.at(-1).close(false); };
/** The small window of a clicked object leaves the keys to the viewport, everything else takes them. */
const isQuick = (entry) => entry.el.classList.contains("pop-quick");
export const blocked = () => stack.some((entry) => !isQuick(entry));

addEventListener("pointerdown", (event) => {
  hideTip();
  while (stack.length) {
    const top = stack.at(-1);
    if (top.el.contains(event.target) || top.owner?.contains(event.target) || event.target.closest?.(".toasts, .tour")) return;
    top.close(false);
  }
}, true);
addEventListener("keydown", (event) => {
  if (event.key !== "Escape") return;
  hideTip();
  if (!stack.length) return;
  const quick = isQuick(stack.at(-1));
  stack.at(-1).close();
  if (quick) return;
  event.preventDefault();
  event.stopImmediatePropagation();
}, true);
addEventListener("resize", () => stack.forEach((entry) => entry.place()));
addEventListener("blur", () => hideTip());

/** A window in the middle, with a title bar. Closes with Escape, the cross, or a click beside it. */
export function dialog({ title, icon: name, className = "", testid, onclose, closable = true }, ...content) {
  closeAll();
  const opener = document.activeElement;
  const id = `dialog-${testid ?? title}`.replace(/\W/g, "-");
  const el = h("dialog", { class: `dialog ${className}`, "aria-labelledby": id, testid },
    h("header", {}, name && icon(name, "tint"), h("h2", { id, text: title }), closable && iconButton("close", "Close", () => el.close(), { keys: "Esc", class: "close" })),
    ...content);
  el.addEventListener("pointerdown", (event) => {
    if (event.target !== el || !closable) return;
    const box = el.getBoundingClientRect();
    if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) el.close();
  });
  el.addEventListener("cancel", (event) => !closable && event.preventDefault());
  el.addEventListener("close", () => {
    closeAll();
    el.remove();
    onclose?.();
    if (opener?.isConnected) opener.focus({ preventScroll: true });
  });
  document.body.append(el);
  el.showModal();
  return el;
}

let tip = null;
let tipTimer;
let tipFor = null;
let warm = 0;
function showTip(owner) {
  if (!owner.isConnected || owner.getAttribute("aria-expanded") === "true") return;
  tip ??= h("div", { class: "tip", popover: "manual", role: "tooltip" });
  tip.replaceChildren(h("span", { text: owner.dataset.tip }));
  if (owner.dataset.keys) tip.append(h("kbd", { text: owner.dataset.keys }));
  if (tip.parentNode !== host()) host().append(tip);
  if (!tip.matches(":popover-open")) tip.showPopover();
  place(tip, owner, owner.closest(".shelf") && innerWidth > 820 ? "right" : owner.closest(".tabs") ? "left" : owner.closest(".status, .time") ? "top" : "bottom", 7);
  warm = performance.now();
}
export function hideTip() {
  clearTimeout(tipTimer);
  tipFor = null;
  if (tip?.isConnected && tip.matches(":popover-open")) tip.hidePopover();
}
addEventListener("pointerover", (event) => {
  if (event.pointerType === "touch") return;
  const owner = event.target.closest?.("[data-tip]");
  if (owner === tipFor) return;
  hideTip();
  if (!owner || event.buttons) return;
  tipFor = owner;
  tipTimer = setTimeout(() => showTip(owner), performance.now() - warm < 400 ? 60 : 450);
});
let keyed = 0;
addEventListener("keydown", () => { keyed = performance.now(); }, true);
addEventListener("focusin", (event) => {
  // Only when the keyboard moved the focus, not when the page did.
  if (performance.now() - keyed > 200 || !event.target.dataset?.tip || !event.target.matches(":focus-visible")) return;
  hideTip();
  tipFor = event.target;
  tipTimer = setTimeout(() => showTip(event.target), 350);
});
addEventListener("focusout", hideTip);
