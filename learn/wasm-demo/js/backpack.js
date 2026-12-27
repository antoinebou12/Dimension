// What the two demos about genetic algorithms share.

export const MIXING = [["coins", "Toss a coin for each item"], ["one", "Cut once"], ["two", "Cut twice"]];

/** Items with the best value per weight first, and a backpack that carries 40% of them. */
export function backpackItems({ geneticItems }, count, seed) {
  const all = geneticItems(count, seed);
  const items = Array.from({ length: count }, (_, i) => ({ weight: all[2 * i], value: all[2 * i + 1] }));
  items.sort((a, b) => b.value / b.weight - a.value / a.weight);
  const whole = items.reduce((sum, { weight }) => sum + weight, 0);
  return { items, limit: Math.floor(0.4 * whole), flat: Uint32Array.from(items.flatMap(({ weight, value }) => [weight, value])) };
}
