// Play, pause and a slider for a demo that can show any moment, forward and backward.

/**
 * Adds the controls to a row from `controls` of ui.js. The film plays once by itself. For people who
 * want no motion, it rests at the moment `still` instead.
 */
export function film(bar, { seconds, still }) {
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let time = calm ? still : 0;
  let playing = !calm;
  let changed = true;

  const play = bar.button("Pause", () => {
    if (!playing && time >= seconds) time = 0;
    playing = !playing;
    changed = true;
  });
  // “Pause” is longer than “Play”, and the row should not jump.
  play.style.minWidth = "4.6rem";
  bar.button("Start again", () => {
    time = 0;
    playing = !calm;
    changed = true;
  });
  const slider = bar.slider("Time", { min: 0, max: seconds, step: 0.01, value: time, format: (v) => `${v.toFixed(2)} s` }, (v) => {
    time = v;
    playing = false;
    changed = true;
  });

  return {
    get time() {
      return time;
    },
    /** Something else has changed, so the film starts again. Without motion, it shows the same moment. */
    again() {
      if (!calm) [time, playing] = [0, true];
      changed = true;
    },
    /** Something else has changed, and the film goes on. After its end, it starts again. */
    goOn() {
      if (time >= seconds) this.again();
      changed = true;
    },
    /** Call once per frame. Returns whether there is something new to draw. */
    tick(dt) {
      if (playing) {
        time = Math.min(seconds, time + dt);
        playing = time < seconds;
        changed = true;
      }
      if (!changed) return false;
      changed = false;
      slider.value = time;
      const label = playing ? "Pause" : "Play";
      if (play.textContent !== label) play.textContent = label;
      return true;
    },
  };
}
