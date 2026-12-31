// Starts the studio and runs the one loop that everything else follows.
import { catalog, frame, inspect, load, run, state, stats, statsNow, studio } from "./bridge.js";
import { $, errorText, h } from "./dom.js";
import { buildCamera, paintCamera } from "./camera.js";
import { buildDrawbar } from "./drawbar.js";
import { autosave, listenForDrops, openAddress } from "./files.js";
import { buildInspector } from "./inspector.js";
import { buildSide } from "./layout.js";
import { buildPhysics } from "./physics.js";
import { buildMap, paintMap } from "./map.js";
import { listenForKeys, showShortcuts } from "./shortcuts.js";
import { buildShelf } from "./shelf.js";
import { buildStatus } from "./status.js";
import { remembered } from "./store.js";
import { buildTimeline } from "./timeline.js";
import { toast } from "./toast.js";
import { buildTopbar } from "./topbar.js";
import { inviteToTour } from "./tour.js";
import { buildTree } from "./tree.js";
import { buildViewbar } from "./viewbar.js";
import { traceView } from "./traced.js";
import { attach, buildViewport, drawIfNew, redraw, resize } from "./viewport.js";
import { showWelcome } from "./welcome.js";

const query = new URLSearchParams(location.search);

function stopped(error) {
  $("boot")?.remove();
  document.body.append(h("div", { class: "boot", role: "alert" }, h("img", { src: "../mathlib/icon.svg", alt: "", width: 72, height: 72 }), h("p", { text: "The studio could not start" }), h("small", { text: errorText(error) }),
    h("button", { type: "button", class: "btn", text: "Load again", onclick: () => location.reload() })));
}

async function start() {
  await load();
  buildTopbar();
  buildShelf();
  buildSide(buildTree(), buildInspector());
  buildViewport();
  buildCamera();
  buildMap();
  buildViewbar();
  buildDrawbar();
  buildTimeline();
  buildStatus();
  listenForKeys();
  listenForDrops();
  resize();
  const asked = await openAddress(query);
  buildPhysics();
  frame(0);
  const wanted = { webgpu: "webgpu", webgl2: "webgl2" }[query.get("backend")] ?? "auto";
  await attach(wanted);
  window.DimensionStudio = { run, state, stats: statsNow, inspect, catalog, studio };

  let last = performance.now();
  let failed = 0;
  const loop = (now) => {
    // After a pause of the tab the simulation goes on, it does not catch up.
    const ms = Math.min(250, now - last);
    last = now;
    try {
      if (frame(ms)) redraw();
      paintCamera(stats().time);
      paintMap();
      drawIfNew(now);
      traceView(now);
      failed = 0;
    } catch (error) {
      console.error(error);
      if (failed++ === 0) toast(errorText(error), "bad");
      if (failed > 5) return stopped(error);
    }
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  $("boot").remove();
  document.documentElement.dataset.ready = "true";
  autosave();

  if (location.hash === "#shortcuts") return showShortcuts();
  const quiet = query.get("tutorial") === "0";
  if (!asked) showWelcome().addEventListener("close", () => !quiet && invite());
  else if (!quiet) invite();
}
const invite = () => !remembered("toured") && !document.querySelector(".tour") && inviteToTour();

start().catch((error) => {
  console.error(error);
  stopped(error);
});
