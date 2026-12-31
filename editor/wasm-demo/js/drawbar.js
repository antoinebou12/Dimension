// What the tool that draws in 2D makes: the kind of outline, and what it is made of. Always in sight while one draws.
import { inspect, onState, setField } from "./bridge.js";
import { $, h, setAttr } from "./dom.js";
import { icon } from "./icons.js";

export function buildDrawbar() {
  const bar = h("div", { class: "drawbar", role: "toolbar", "aria-label": "Draw", testid: "drawbar", hidden: true });
  $("view").append(bar);
  const fields = () => inspect("tool")?.sections.flatMap((s) => s.fields) ?? [];
  const field = (icon) => fields().find((f) => f.icon === icon);

  /** One button for each choice. */
  const choices = (of) => h("div", { role: "radiogroup", "aria-label": of.label }, of.options.map((o) => h("button", {
    type: "button", role: "radio", class: "vb", "aria-label": o.label, tip: o.label, data: { value: o.value }, testid: `draw-${o.value}`,
    onclick: () => { const now = field(of.icon); if (now) setField(now, o.value); },
  }, icon(o.icon))));
  const mark = (row, value) => { for (const b of row.children) setAttr(b, "aria-checked", b.dataset.value === value); };

  let shapes = null, materials = null, cut = null;
  function build() {
    shapes = choices(field("polygon"));
    materials = choices(field("material"));
    cut = h("button", { type: "button", class: "vb cut-out", "aria-label": field("cut").label, tip: field("cut").hint, "aria-pressed": "false", testid: "draw-cut", onclick: () => { const now = field("cut"); setField(now, !now.value); } }, icon("cut"));
    bar.append(h("div", {}, shapes, h("i", { class: "bar-line" }), cut), materials);
  }

  onState((s, changed) => {
    if (!changed("tool", "space", "revision")) return;
    const on = s.tool === "draw" && s.space === "2d";
    bar.hidden = !on;
    if (!on) return;
    if (!shapes) build();
    mark(shapes, field("polygon").value);
    const material = field("material");
    // A hole is made of nothing.
    materials.hidden = !material;
    if (material) mark(materials, material.value);
    setAttr(cut, "aria-pressed", field("cut").value);
    cut.classList.toggle("on", field("cut").value);
  });
}
