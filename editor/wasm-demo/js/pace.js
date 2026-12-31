// Where drawing is slow, a picture gets fewer pixels while something moves, and all of them at rest.
const SLOW = 80;
const GOAL = 45;
const FAST = 24;
const LEAST = 0.3;
/** Longer than this, in ms, nobody waits for a sharp picture. */
const PATIENCE = 1200;

let share = 1;
let most = 1;
let whole = 0;
let calm = 0;
let last = 0;
let spent = 0;
let times = [];

/** Of the pixels along each side. */
export const resolution = () => share;
export const canBeSharp = (now) => share < 1 && whole < PATIENCE && now - last > 300 + whole;

export function forget() {
  share = most = 1;
  whole = calm = last = 0;
  times = [];
}

/** After a picture whose turn began at `now`. The time that the page itself needed does not count. */
export function drew(now) {
  const time = now - last - spent;
  const follows = last > 0 && now - last < 5000 && !document.hidden;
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
  calm = middle < FAST ? calm + 1 : 0;
  if (middle > SLOW) {
    most = 0.9 * share;
    share = Math.max(LEAST, share * Math.sqrt(GOAL / middle));
  } else if (calm > 0 && share < most) {
    share = Math.min(most, 1.3 * share);
  } else if (calm > 40) {
    // Perhaps the scene has become lighter.
    most = Math.min(1, 1.3 * most);
    calm = 0;
  }
}
