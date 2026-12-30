/** Starts the sections about numerical methods. Each one is in its own file. */
import { initLib, byId, showError, needRebuild } from "../shared.js";
import { interpolation } from "./interpolation.js";
import { ode } from "./ode.js";
import { quadrature } from "./quadrature.js";
import { roots } from "./roots.js";
import { slopes } from "./slopes.js";

try {
  const lib = await initLib();
  if (typeof lib.Curve !== "function") throw new Error(needRebuild);
  roots(byId("roots-lab"), lib);
  quadrature(byId("quad-lab"), lib);
  slopes(byId("diff-lab"), lib);
  ode(byId("ode-lab"), lib);
  interpolation(byId("interpolation-lab"), lib);
} catch (error) {
  showError(error.message || String(error));
}
