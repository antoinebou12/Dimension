// Plays samples that Rust computed. Call `play` only after a click: browsers ask for that.

const VOLUME = 0.2;
const FADE = 0.03;
let audio = null;
let playing = null;

/** Plays the samples once with a moderate volume, and stops what played before. */
export function play(samples, rate) {
  audio ??= new AudioContext();
  audio.resume();
  playing?.stop();
  const buffer = audio.createBuffer(1, samples.length, rate);
  // Loud results of a filter get quieter, so that nothing is cut off.
  const highest = samples.reduce((most, x) => Math.max(most, Math.abs(x)), 1);
  buffer.copyToChannel(Float32Array.from(samples, (x) => x / highest), 0);
  playing = audio.createBufferSource();
  playing.buffer = buffer;
  // Fade in and out, because a sudden edge would click.
  const volume = audio.createGain();
  const [now, end] = [audio.currentTime, audio.currentTime + buffer.duration];
  volume.gain.setValueAtTime(0, now);
  volume.gain.linearRampToValueAtTime(VOLUME, now + FADE);
  volume.gain.setValueAtTime(VOLUME, end - FADE);
  volume.gain.linearRampToValueAtTime(0, end);
  playing.connect(volume).connect(audio.destination);
  playing.start();
}
