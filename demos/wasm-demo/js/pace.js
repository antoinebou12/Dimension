// How finely the 3D pictures of a page are drawn. A device without a strong graphics card gets coarser
// ones, which is better than few of them.

/** A picture that takes longer is slow, in seconds, and the smallest share of the points of the screen. */
const [SLOW, LEAST] = [0.04, 0.35];
/** So many pictures are compared. The fastest one counts, so a short break does not matter. */
const COUNT = 5;
let share = 1;
let times = [];
let asked = false;
let before = null;
/** Pictures until the next try, and how many it will be after the next failed one. */
let [wait, pause] = [0, 30];

/** Takes the seconds since the last picture of the page. */
export function pace(seconds) {
  if (asked && wait > 0) wait -= 1;
  else if (asked) times.push(seconds);
  asked = false;
  if (times.length < COUNT) return;
  const fastest = Math.min(...times);
  times = [];
  const slow = fastest > SLOW;
  if (before && (share > before.share ? slow : fastest > 0.85 * before.fastest)) {
    // Sharper pictures take too long, or something else takes the time and coarser ones do not help.
    share = before.share;
    before = null;
    wait = pause;
    pause *= 2;
  } else if (slow && share > LEAST) {
    before = { fastest, share };
    share = Math.max(LEAST, share * Math.max(0.5, Math.sqrt((0.6 * SLOW) / fastest)));
  } else if (fastest < 0.5 * SLOW && share < 1) {
    // It was only slow for a while, for example while the page was loading.
    before = { fastest, share };
    share = Math.min(1, 1.5 * share);
  } else before = null;
}

/** Gives a hidden canvas the size of the one of a view, or less if the page is slow. */
export function fitTo(canvas, { canvas: shown }) {
  asked = true;
  const [width, height] = [shown.width, shown.height].map((v) => Math.max(1, Math.round(share * v)));
  if (canvas.width !== width) canvas.width = width;
  if (canvas.height !== height) canvas.height = height;
}
