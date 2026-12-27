// What the demos about spots and stripes share: the settings with a name and the colors of a dish.

import { table } from "./fields.js";

/** From much U in dark blue to much V in a light sand color. The same in both themes. */
export const DISH_COLORS = table("#0a1a33", "#123f66", "#1b8a94", "#e3c978", "#fff6de");

/** Feed, kill, and how many drops to start with. */
export const NAMED = {
  cells: { feed: 0.0367, kill: 0.0649, drops: 7 },
  spots: { feed: 0.03, kill: 0.062, drops: 9 },
  stripes: { feed: 0.046, kill: 0.063, drops: 9 },
  coral: { feed: 0.0545, kill: 0.062, drops: 6 },
  holes: { feed: 0.039, kill: 0.058, drops: 9 },
  waves: { feed: 0.018, kill: 0.051, drops: 6 },
};
