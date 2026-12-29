import { h } from "./ui.js";

/** A place for the picture on the left, and one for controls and plots on the right. */
export function sides(root) {
  const both = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, ...both));
  return both;
}
