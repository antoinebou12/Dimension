// Images on a canvas, with sharp pixels when they are enlarged.

import { colors, rgb } from "./view.js";

/** An image of `width` × `height` pixels that can be drawn at any size. */
export class Pixels {
  constructor(width, height) {
    Object.assign(this, { width, height });
    this.canvas = document.createElement("canvas");
    [this.canvas.width, this.canvas.height] = [width, height];
    this.context = this.canvas.getContext("2d");
    this.image = this.context.createImageData(width, height);
    this.image.data.fill(255);
  }

  /** Takes red, green, blue and opacity from 0 to 255 for each pixel, row by row from the top. */
  rgba(bytes) {
    this.image.data.set(bytes);
    this.context.putImageData(this.image, 0, 0);
    return this;
  }

  /** Takes red, green and blue from 0 to 255. */
  rgb(bytes) {
    const { data } = this.image;
    for (let i = 0, k = 0; k < bytes.length; i += 4, k += 3) {
      data[i] = bytes[k];
      data[i + 1] = bytes[k + 1];
      data[i + 2] = bytes[k + 2];
    }
    this.context.putImageData(this.image, 0, 0);
    return this;
  }

  /** Takes one brightness from 0 to 255 for each pixel. */
  gray(bytes) {
    return this.paint((i) => [bytes[i], bytes[i], bytes[i]]);
  }

  /** Asks for red, green and blue of each pixel. */
  paint(colorOf) {
    const { data } = this.image;
    for (let i = 0; i < this.width * this.height; i++) {
      const [r, g, b] = colorOf(i);
      data[4 * i] = r;
      data[4 * i + 1] = g;
      data[4 * i + 2] = b;
    }
    this.context.putImageData(this.image, 0, 0);
    return this;
  }

  /** Draws the image into a rectangle, in the pixels of the page. */
  draw(context, x, y, width, height, { smooth = false } = {}) {
    context.imageSmoothingEnabled = smooth;
    context.drawImage(this.canvas, x, y, width, height);
  }

  /** Draws the image as large as possible in the middle of a `View`, and returns its rectangle. */
  fit(view, { smooth = false, margin = 0 } = {}) {
    const scale = Math.min((view.width - 2 * margin) / this.width, (view.height - 2 * margin) / this.height);
    const [w, h] = [this.width * scale, this.height * scale];
    const [x, y] = [(view.width - w) / 2, (view.height - h) / 2];
    this.draw(view.context, x, y, w, h, { smooth });
    return { x, y, scale };
  }
}

/** Colors for numbers from −1 to 1, like `diverging` of view.js, but as a fast table for images. */
export function divergingTable() {
  const [low, mid, high] = [rgb(colors.low), rgb(colors.mid), rgb(colors.high)];
  const table = Array.from({ length: 511 }, (_, i) => {
    const t = i / 255 - 1;
    const end = t < 0 ? low : high;
    return mid.map((m, k) => Math.round(m + (end[k] - m) * Math.abs(t)));
  });
  return (value) => table[Math.round((Math.max(-1, Math.min(1, value || 0)) + 1) * 255)];
}
