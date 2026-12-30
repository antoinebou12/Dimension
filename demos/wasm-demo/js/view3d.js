// Starts a 3D demo (render, physics, kinematics, geometry) and connects the controls of its page.
// The page only says which function of the WASM module a control calls:
//
//   <button data-call="spawn_sphere">                 calls spawn_sphere()
//   <div data-choice="set_solver"><button value="xpbd">   one of several; calls set_solver("xpbd")
//   <select data-choice="set_demo">                   the same as a list
//   <input type="range" data-number="set_exposure">   calls set_exposure(0.5) while it moves
//   <input type="checkbox" data-toggle="set_debug">   calls set_debug(true)
//   <button data-toggle="set_debug">                  the same as a button that stays down
//   <button data-tool="sphere">                       shows an icon of icons.js, its text is the tooltip
//   <div data-places="../render/photos/">             buttons for the photos around the scene
//   <span data-text="get_target_position">            shows what the function returns
//   <span data-stat="fps">                            fps, ms or count, from the demo itself
//
// The page needs a <canvas id="canvas"> and an element #error with #error-message inside.

import { drawIcons } from "./icons.js";

drawIcons();

/** Shows why there is no picture. */
export function showError(message) {
  document.getElementById("error-message").textContent = String(message);
  document.getElementById("error").classList.add("visible");
}

/** A row of buttons of which one is active. Returns a function that marks another one. */
export function connectChoice(root, onChoose) {
  const buttons = [...root.querySelectorAll("button")];
  const mark = (value) => {
    for (const button of buttons) {
      button.classList.toggle("active", button.value === value);
      button.setAttribute("aria-pressed", button.value === value);
    }
  };
  for (const button of buttons) {
    button.addEventListener("click", () => {
      mark(button.value);
      onChoose(button.value);
    });
  }
  mark((buttons.find((b) => b.classList.contains("active")) ?? buttons[0])?.value);
  return mark;
}

/** A photo of all directions: a picture, and how bright each part of it really is. */
function loadPhoto(folder, name) {
  return Promise.all([`${name}.jpg`, `${name}-range.jpg`].map(async (file) => {
    const answer = await fetch(folder + file);
    if (!answer.ok) throw new Error(`${file}: ${answer.status}`);
    return new Uint8Array(await answer.arrayBuffer());
  }));
}

/** Connects the buttons for the places. The last one opens a file of the visitor. */
function connectPlaces(root, demo) {
  const picker = Object.assign(document.createElement("input"), { type: "file", accept: ".hdr", hidden: true });
  picker.setAttribute("aria-label", "360° photo");
  root.after(picker);
  let shown = root.querySelector("button").value;
  let wanted = shown;
  const mark = connectChoice(root, async (name) => {
    if (name === "own") {
      mark(shown);
      picker.click();
      return;
    }
    wanted = name;
    try {
      const photo = await loadPhoto(root.dataset.places, name);
      // Another place was chosen in the meantime.
      if (wanted !== name) return;
      demo.show_photo(...photo);
      shown = name;
    } catch (error) {
      root.title = String(error);
      mark(shown);
    }
  });
  picker.addEventListener("change", async () => {
    const [file] = picker.files;
    picker.value = "";
    if (!file) return;
    try {
      demo.show_hdr(new Uint8Array(await file.arrayBuffer()));
      mark(shown = wanted = "own");
      root.title = file.name;
    } catch (error) {
      root.title = String(error);
      alert(`This photo cannot be shown. ${error}`);
    }
  });
}

/** Loads the module, starts the demo and returns the module, or null if it cannot start. */
export async function start3d(address) {
  const stats = {};
  // The WASM calls these two.
  window.set_stats_overlay = (fps, ms, gpu, count) => Object.assign(stats, { fps, ms, count });
  window.show_render_error = showError;

  const places = document.querySelector("[data-places]");
  // Without the photo, the demo starts in a painted studio.
  const photo = places && loadPhoto(places.dataset.places, places.querySelector("button").value).catch(() => null);

  let demo;
  try {
    demo = await import(address);
    await demo.default();
  } catch (error) {
    showError(error);
    return null;
  }
  try {
    if (await photo) demo.show_photo(...(await photo));
  } catch (error) {
    console.warn(error);
  }

  if (places) connectPlaces(places, demo);
  for (const slider of document.querySelectorAll("[data-number]")) {
    slider.addEventListener("input", () => demo[slider.dataset.number](slider.valueAsNumber));
  }

  for (const button of document.querySelectorAll("[data-call]")) {
    button.addEventListener("click", () => demo[button.dataset.call]());
  }
  for (const root of document.querySelectorAll("[data-choice]")) {
    const choose = demo[root.dataset.choice];
    if (root.matches("select")) root.addEventListener("change", () => choose(root.value));
    else connectChoice(root, choose);
  }
  for (const box of document.querySelectorAll("[data-toggle]")) {
    const change = demo[box.dataset.toggle];
    if (box.matches("input")) box.addEventListener("change", () => change(box.checked));
    else {
      box.setAttribute("aria-pressed", "false");
      box.addEventListener("click", () => {
        const on = box.classList.toggle("active");
        box.setAttribute("aria-pressed", on);
        change(on);
      });
    }
  }

  const show = { fps: (v) => v.toFixed(0), ms: (v) => `${v.toFixed(1)} ms`, count: (v) => String(Math.round(v)) };
  setInterval(() => {
    for (const place of document.querySelectorAll("[data-stat]")) {
      const value = stats[place.dataset.stat];
      if (value !== undefined) place.textContent = show[place.dataset.stat](value);
    }
    for (const place of document.querySelectorAll("[data-text]")) {
      const folded = place.closest("details:not([open])");
      if (!folded) place.textContent = demo[place.dataset.text]() || "–";
    }
  }, 150);
  return demo;
}
