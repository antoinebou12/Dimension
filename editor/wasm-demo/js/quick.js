// The small window next to a clicked object, with the few things that people change most.
import { act, fieldsOf, inspect, nodeOf, onState, state } from "./bridge.js";
import { invoke, objectMenu } from "./commands.js";
import { h, iconButton, isPhone, setText } from "./dom.js";
import { fieldList } from "./fields.js";
import { icon } from "./icons.js";
import { openDrawer } from "./layout.js";
import { showMenu } from "./menu.js";
import { popover } from "./popover.js";

/** Color and material first, then what decides how it moves. Lights, decals and joints show their own fields. */
function quickFields(group) {
  const own = { light: "light", decal: "decal", joint: "object" }[group];
  if (own && inspect(own)) return fieldsOf(own).filter((f) => !["button", "info", "text"].includes(f.type)).slice(0, 4);
  const material = fieldsOf("material");
  return [material.find((f) => f.type === "color"), material.find((f) => f.type === "choice"), ...["pin", "mass", "friction"].map((name) => fieldsOf("physics").find((f) => f.icon === name && (name === "pin" || ["number", "slider"].includes(f.type))))].filter(Boolean);
}

export function showQuick(id, point) {
  const first = nodeOf(id);
  if (!first) return;
  const body = h("div", { class: "fields" });
  const rows = fieldList(body);
  const name = h("h3");
  const show = () => {
    const node = nodeOf(id);
    if (!node || state().selection[0] !== id) return open.close(false);
    setText(name, node.name);
    rows(quickFields(node.group));
  };
  const then = (f) => () => { open.close(false); f(); };
  const more = iconButton("more", "More", () => showMenu(objectMenu(), more, { label: "More" }), { "aria-expanded": "false" });
  const actions = h("footer", {},
    iconButton("focus", "Look at it", () => invoke("focus"), { keys: "F" }),
    iconButton("copy", "Duplicate", then(() => invoke("duplicate")), { keys: "Shift+D" }),
    iconButton("eye-off", "Hide", then(() => act({ type: "show", id, value: false }))),
    iconButton("trash", "Delete", then(() => invoke("delete")), { keys: "X", testid: "quick-delete" }),
    h("span", { class: "grow" }),
    isPhone() && iconButton("settings", "All properties", then(() => openDrawer(true))), more);
  // A little beside the pointer, so that the object stays in sight.
  const open = popover({ x: point.x + 18, y: point.y - 18, width: 0, height: 36 },
    h("div", { class: "quick", data: { group: first.group } }, h("header", {}, icon(first.icon, "tint"), name), body, actions),
    { side: "right", gap: 10, label: `Quick settings of ${first.name}`, focus: false, className: "pop-quick", testid: "quick", onclose: () => stop() });
  const stop = onState(show);
  show();
}
