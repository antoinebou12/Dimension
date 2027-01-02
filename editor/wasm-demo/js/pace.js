// Where drawing is slow, a picture gets fewer pixels while something moves, and all of them at rest.
const SLOW = 80;
const GOAL = 45;
const FAST = 24;
const LEAST = 0.3;
/** Longer than this, in ms, nobody waits for a sharp picture. */
const PATIENCE = 1200;

const touch = matchMedia("(any-pointer: coarse)");
let share = 1;
let most = 1;
let whole = 0;
let calm = 0;
let last = 0;
let spent = 0;
let times = [];

/** Of the pixels along each side. */
export const resolution = () => share;

// Keep the backing store within budget on Retina tablets, including in split view.
export function pixelRatio(width, height, ratio, fraction) {
  if (!touch.matches) return ratio * fraction;
  const budget = 3_000_000;
  return Math.min(ratio, 2, Math.sqrt(budget / (width * height))) * fraction;
}
export const canBeSharp = (now) => share < 1 && whole < PATIENCE && now - last > 300 + whole;

export function forget() {
  share = most = touch.matches ? 0.75 : 1;
  whole = calm = last = 0;
  times = [];
}

/** After a picture whose turn began at `now`. The time that the page itself needed does not count. */
export function drew(now) {
  const time = now - last - spent;
  const follows = last > 0 && now - last < (touch.matches ? 500 : 5000) && !document.hidden;
  last = now;
  spent = performance.now() - now;
  if (!follows) {
    times = [];
    return;
  }
  times.push(time);
  if (times.length < (Math.min(...times) > 300 ? 2 : 5)) return;
  const middle = times.sort((a, b) => a - b)[times.length >> 1];
  times = [];
  whole = middle / share ** 2;
  calm = middle < (touch.matches ? 18 : FAST) ? calm + 1 : 0;
  if (middle > (touch.matches ? 32 : SLOW)) {
    most = 0.9 * share;
    share = Math.max(LEAST, share * Math.sqrt((touch.matches ? 22 : GOAL) / middle));
  } else if (calm > 0 && share < most) {
    share = Math.min(most, 1.3 * share);
  } else if (calm > 40) {
    // Perhaps the scene has become lighter.
    most = Math.min(touch.matches ? 0.75 : 1, 1.3 * most);
    calm = 0;
  }
}
