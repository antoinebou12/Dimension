// Runs a simulation on the card as fast as the time goes by, and never asks for more than it can do.

import { icon, iconButton } from "../icons.js";
import { digits } from "../ui.js";

/** Steps in one picture to catch up, and while it skips ahead. */
const [MOST, HURRY] = [3, 30];

/** Meters per second, and millimeters if it is slow. */
export const speedText = (v) => (v < 0.1 ? `${digits(1000 * v, 2)} mm/s` : `${digits(v, 2)} m/s`);

export class Clockwork {
  /** Adds the buttons to `bar`. `restart` builds the scene again. */
  constructor(bar, restart) {
    Object.assign(this, { running: true, ahead: 0, late: 0, open: 0, pace: 1 / 60 });
    this.button = iconButton(bar, "pause", "Pause", () => this.pause(this.running));
    this.skip = iconButton(bar, "next", "Ten seconds later", () => (this.ahead += Math.round(10 / this.pace)));
    iconButton(bar, "again", "Start again", restart);
  }

  pause(stop) {
    this.running = !stop;
    const words = stop ? "Play" : "Pause";
    this.button.title = words;
    this.button.setAttribute("aria-label", words);
    this.button.replaceChildren(icon(words.toLowerCase()));
  }

  /** Starts again, with steps of `pace` seconds. */
  reset(pace) {
    Object.assign(this, { ahead: 0, late: 0, pace });
  }

  /** Calls `step` as often as the time asks for. Returns how often that was, or null if the card is busy. */
  tick(card, dt, step) {
    // The card works on its own. If it is still busy with the pictures before, wait.
    if (this.open > 2) return null;
    this.late = this.running ? Math.min(this.late + dt, MOST * this.pace) : 0;
    let count = Math.floor(this.late / this.pace + 1e-6);
    this.late -= count * this.pace;
    if (this.ahead > 0) {
      count = Math.min(HURRY, this.ahead);
      this.ahead -= count;
    }
    for (let i = 0; i < count; i++) step(i === 0);
    this.open += 1;
    card.device.queue.onSubmittedWorkDone().then(() => (this.open -= 1));
    return count;
  }
}
