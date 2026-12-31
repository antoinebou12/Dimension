// Menus as in a desktop app: one bar, submenus, shortcuts, mouse and keyboard.
import { h } from "./dom.js";
import { icon } from "./icons.js";
import { closeAll, popover } from "./popover.js";

const entries = (menu) => [...menu.querySelectorAll(":scope > [role^='menuitem']")];

/**
 * Items are `"-"` for a line, or `{label, icon, group, keys, run, checked, radio, disabled, items}`.
 * `step` is called with 1 or -1 when the arrow keys leave the menu sideways.
 */
export function showMenu(items, anchor, { side = "bottom", label = "Menu", step, className = "", testid, onclose } = {}) {
  let sub = null;
  let timer;
  const list = (typeof items === "function" ? items() : items).filter(Boolean);
  const openSub = (el, item, focus) => {
    if (sub?.owner === el) {
      if (focus) entries(sub.el.firstChild)[0]?.focus();
      return;
    }
    sub?.close(false);
    sub = showMenu(item.items, el, { side: "right", label: item.label, step, onclose: () => { sub = null; } });
    (focus ? entries(sub.el.firstChild)[0] : el)?.focus({ preventScroll: true });
  };
  const menu = h("div", { class: `menu ${className}`, role: "menu", "aria-label": label }, list.map((item) => {
    if (item === "-") return h("hr", { role: "separator" });
    if (item.heading) return h("p", { class: "menu-heading", role: "presentation", text: item.heading });
    const kind = item.checked === undefined ? "menuitem" : item.radio ? "menuitemradio" : "menuitemcheckbox";
    const el = h("button", {
      type: "button", role: kind, tabIndex: -1, disabled: !!item.disabled, class: item.danger ? "danger" : "",
      "aria-checked": item.checked === undefined ? undefined : String(!!item.checked),
      "aria-haspopup": item.items ? "menu" : undefined, "aria-expanded": item.items ? "false" : undefined,
      "aria-keyshortcuts": item.keys?.replace("Ctrl", "Control"),
      data: item.group ? { group: item.group } : {}, testid: item.testid,
    }, item.picture ?? (item.icon ? icon(item.icon, item.group ? "tint" : "") : h("i")), h("span", { text: item.label }),
      item.checked && icon("check", "s mark"), item.keys && h("kbd", { text: item.keys }), item.items && icon("chevron-right", "s"));
    el.addEventListener("click", () => {
      if (item.items) return openSub(el, item, true);
      closeAll();
      item.run?.();
    });
    el.addEventListener("pointerenter", (event) => {
      if (event.pointerType === "touch" || el.disabled) return;
      el.focus({ preventScroll: true });
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (!el.isConnected) return;
        if (item.items) openSub(el, item, false);
        else if (sub) { sub.close(false); el.focus({ preventScroll: true }); }
      }, 110);
    });
    return el;
  }));
  let typed = "";
  let typedAt = 0;
  menu.addEventListener("keydown", (event) => {
    if (!menu.contains(event.target)) return;
    const all = entries(menu).filter((el) => !el.disabled);
    const at = all.indexOf(document.activeElement);
    const go = (i) => all[(i + all.length) % all.length]?.focus();
    const item = list.filter((i) => i !== "-" && !i.heading)[entries(menu).indexOf(document.activeElement)];
    const handled = {
      ArrowDown: () => go(at + 1),
      ArrowUp: () => go(at < 0 ? -1 : at - 1),
      Home: () => go(0),
      End: () => go(-1),
      ArrowRight: () => (item?.items ? openSub(document.activeElement, item, true) : step?.(1)),
      ArrowLeft: () => (side === "right" ? entry.close() : step?.(-1)),
      Tab: () => closeAll(),
    }[event.key];
    if (handled) {
      handled();
    } else if (event.key.length === 1 && event.key !== " " && !event.ctrlKey && !event.metaKey) {
      typed = event.timeStamp - typedAt < 700 ? typed + event.key.toLowerCase() : event.key.toLowerCase();
      typedAt = event.timeStamp;
      const from = typed.length > 1 ? at : at + 1;
      const next = [...all.slice(Math.max(0, from)), ...all].find((el) => el.textContent.toLowerCase().startsWith(typed));
      next?.focus();
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  });
  const entry = popover(anchor, menu, { side, gap: side === "right" ? 2 : 4, className: "pop-menu", role: "presentation", focus: false, onclose: () => { clearTimeout(timer); onclose?.(); }, testid });
  if (side !== "right") entries(menu).find((el) => !el.disabled)?.focus({ preventScroll: true });
  return entry;
}

/** The bar. `menus` is a list of `{label, items}`; items may be a function that is asked at each opening. */
export function menuBar(menus) {
  let open = -1;
  const show = (i) => {
    const at = (i + buttons.length) % buttons.length;
    buttons.forEach((b, k) => { b.tabIndex = k === at ? 0 : -1; });
    // A panel is no menu, so the arrow keys only stop there.
    if (!menus[at].items) {
      closeAll();
      buttons[at].focus();
      return;
    }
    showMenu(menus[at].items, buttons[at], { label: menus[at].label, step: (by) => show(at + by), testid: `menu-${menus[at].label.toLowerCase()}` });
    open = at;
  };
  const isOpen = () => buttons[open]?.getAttribute("aria-expanded") === "true";
  const buttons = menus.map((menu, i) => h("button", {
    type: "button", role: "menuitem", tabIndex: i ? -1 : 0, "aria-haspopup": menu.items ? "menu" : undefined, "aria-expanded": menu.items ? "false" : undefined, text: menu.label,
    testid: `bar-${menu.label.toLowerCase()}`, onclick: () => (menu.run ? menu.run() : isOpen() && open === i ? closeAll() : show(i)),
    onpointerenter: (event) => event.pointerType !== "touch" && menu.items && isOpen() && open !== i && show(i),
  }));
  const bar = h("div", { class: "menubar", role: "menubar", "aria-label": "Main menu", testid: "menubar" }, buttons);
  bar.addEventListener("keydown", (event) => {
    const at = buttons.indexOf(document.activeElement);
    const go = (i) => {
      const next = (i + buttons.length) % buttons.length;
      buttons.forEach((b, k) => { b.tabIndex = k === next ? 0 : -1; });
      buttons[next].focus();
    };
    const handled = { ArrowRight: () => go(at + 1), ArrowLeft: () => go(at - 1), Home: () => go(0), End: () => go(-1), ArrowDown: () => (menus[at].run ?? show)(at) }[event.key];
    if (!handled || at < 0) return;
    event.preventDefault();
    handled();
  });
  return bar;
}
