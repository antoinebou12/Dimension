// Sliders for the three weights of a particle swarm, with the usual values of mathlib.

/** 1 / (2 ln 2) and ½ + ln 2, as in the standard swarm. */
const [KEEP, PULL] = [1 / (2 * Math.LN2), 0.5 + Math.LN2];

export function weightSliders(row, onChange) {
  const slider = (label, max, value) => row.slider(label, { min: 0, max, step: 0.01, value: value.toFixed(2), format: (v) => Number(v).toFixed(2) }, onChange);
  const all = [slider("Keep going", 1.1, KEEP), slider("Own best place", 2.5, PULL), slider("Best place of the swarm", 2.5, PULL)];
  return {
    get values() {
      return Float64Array.from(all, (one) => one.value);
    },
  };
}
