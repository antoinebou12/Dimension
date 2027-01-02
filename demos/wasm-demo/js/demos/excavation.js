// Studio owns the viewport, gestures and simulation.
export function mount(root) {
  const frame = root.querySelector("iframe");
  const link = root.querySelector("a");
  const controls = root.querySelector("fieldset[disabled]");
  const status = root.querySelector("output");
  const spaces = root.querySelectorAll("[data-space]");
  const tools = root.querySelectorAll("[data-tool]");
  let studio;
  const hint = "Choose Sculpt to reshape the ground or Field to apply a local force.";

  function load(scene) {
    // Keep the graphics device and compiled shaders when changing dimensions.
    const reuse = studio && studio === frame.contentWindow.DimensionStudio;
    if (reuse && !command({ type: "load_preset", name: scene })) return;
    for (const button of spaces) button.setAttribute("aria-pressed", button.dataset.space === scene);
    link.setAttribute("href", `../../editor/?start=${scene}&tutorial=0`);
    if (reuse) {
      frame.contentWindow.history.replaceState(null, "", link.href);
      status.textContent = hint;
      return;
    }
    controls.disabled = true;
    studio = null;
    root.dataset.state = "loading";
    status.textContent = "Starting Studio…";
    frame.contentWindow.location.replace(link.href);
  }

  function command(action) {
    try {
      studio.run(action);
      return true;
    } catch (error) {
      status.textContent = String(error);
      return false;
    }
  }

  function choose(button) {
    const name = button.dataset.tool;
    if (name === "select" || name === "grab") {
      if (command({ type: "tool", name })) {
        status.textContent = name === "grab"
          ? "Press Play, then drag a moving body to pull it."
          : "Tap a body to select it. Use two fingers to pan or pinch to zoom.";
      }
      return;
    }
    const path = name === "sculpt" ? "tool.sculpt.brush" : "tool.field.kind";
    const select = button.nextElementSibling;
    if (command({ type: "tool", name }) && command({ type: "set", path, value: select.value })) {
      status.textContent = name === "sculpt"
        ? `${select.selectedOptions[0].text} · Drag across the ground.`
        : `${select.selectedOptions[0].text} · Use the pointer in the scene.`;
    }
  }

  for (const button of spaces) button.onclick = () => {
    if (button.getAttribute("aria-pressed") === "false") load(button.dataset.space);
  };
  for (const button of tools) {
    button.onclick = () => choose(button);
    const options = button.nextElementSibling;
    if (options.matches("select")) options.onchange = button.onclick;
  }
  for (const button of controls.querySelectorAll("[data-action]")) {
    button.onclick = () => command({ type: button.dataset.action });
  }

  // Studio also has its own toolbar and keyboard shortcuts.
  function sync() {
    if (!root.isConnected) return;
    const doc = frame.contentDocument;
    if (doc?.URL === link.href && doc.documentElement.dataset.ready === "true") {
      if (studio !== frame.contentWindow.DimensionStudio) {
        studio = frame.contentWindow.DimensionStudio;
        controls.disabled = false;
        document.documentElement.dataset.ready = "true";
        root.dataset.state = "ready";
        status.textContent = hint;
      }
      const { tool, playing } = studio.state();
      for (const button of tools) {
        const pressed = String(tool === button.dataset.tool);
        if (button.getAttribute("aria-pressed") !== pressed) button.setAttribute("aria-pressed", pressed);
      }
      controls.querySelector("[data-action=play]").disabled = playing;
      controls.querySelector("[data-action=pause]").disabled = !playing;
    } else if (doc?.querySelector(".boot[role=alert]")) {
      status.textContent = "Studio could not start. Open the scene in Studio to retry.";
      root.dataset.state = "failed";
    }
    setTimeout(sync, 200);
  }
  load("hill-car");
  sync();
}
