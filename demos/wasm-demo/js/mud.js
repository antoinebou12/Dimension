// What the demos about mud share: the names of the states, and how each one looks.

/** Shares of water where a new state begins. */
const STATES = [[0, "dry sand"], [0.04, "damp sand"], [0.32, "wet sand"], [0.45, "stiff mud"], [0.55, "mud"], [0.65, "soft mud"], [0.72, "slurry"]];

/** The name of soil with a share of water. */
export const kindOf = (water) => STATES.findLast(([from]) => water >= from)[1];

const smooth = (from, to, x) => {
  const t = Math.min(1, Math.max(0, (x - from) / (to - from)));
  return t * t * (3 - 2 * t);
};

/** How brown and how shiny it is, as `SandSurface` takes it. */
export const look = (water) => [Math.min(1, water / 0.35) ** 0.7, smooth(0.38, 0.62, water)];
