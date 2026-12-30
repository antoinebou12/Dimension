/** What the demos about distances share: the distances of the library, for plain lists of numbers. */
export { num } from "../linear/matrix-grid.js";

/** The p of each way to measure. */
export const METRICS = { streets: 1, straight: 2, king: Infinity };
export const TITLES = { streets: "Along streets", straight: "Straight line", king: "Chess king", angle: "Angle" };

export function measures({ WasmVector, WasmDistance }) {
  const between = (measure) => (a, b, ...rest) => {
    const [u, v] = [WasmVector.fromArray(a), WasmVector.fromArray(b)];
    try {
      return measure(u, v, ...rest);
    } finally {
      u.free();
      v.free();
    }
  };
  return {
    minkowski: between(WasmDistance.minkowski),
    similarity: between(WasmDistance.cosineSimilarity),
    angular: between(WasmDistance.cosineDistance),
  };
}

export const fixed = (x, places = 2) => (Math.abs(x) < 0.5 * 10 ** -places ? 0 : x).toFixed(places).replace("-", "−");
