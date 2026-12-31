// The styles of `algorithms::rendering::styles`, with the slider for each one and what to say about it.

const pixels = (v) => `${v} px`;

export const STYLES = [
  {
    id: "cartoon", name: "Cartoon", ink: true,
    marks: { name: "Steps of light", min: 2, max: 8, value: 3 },
    text: "The light is rounded to a few steps. A smooth change becomes a hard edge, as in a film that was painted by hand.",
    tones: "Few steps, no marks",
  },
  {
    id: "warm", name: "Warm and cold", ink: true,
    marks: { name: "Strength", min: 0, max: 1, step: 0.05, value: 0.7, format: (v) => v.toFixed(2) },
    text: "Sides that face the lamp are warm, and the others are cold. Nothing gets black, so you see the form everywhere. Books about machines use it.",
    tones: "The hue changes more than the brightness",
  },
  {
    id: "strokes", name: "Pen strokes", ink: true,
    marks: { name: "Space between strokes", min: 4, max: 20, value: 8, format: pixels, pixels: true },
    text: "Up to four layers of strokes cross where it is dark, and each one gets thicker first. The strokes belong to a place on the thing. Turn the scene: they stick to it.",
    tones: "Thicker strokes, then more layers",
  },
  {
    id: "dots", name: "Printed dots", ink: false,
    marks: { name: "Space between dots", min: 4, max: 20, value: 7, format: pixels, pixels: true },
    text: "A printer has only four inks. Large dots mean much ink. Each ink has its own angle, or the dots would make ugly waves together.",
    tones: "The size of the dots changes, not their color",
  },
  {
    id: "oil", name: "Oil paint", ink: false,
    marks: { name: "Size of the brush", min: 1, max: 14, value: 6, format: pixels, pixels: true },
    text: "Each pixel looks at the four squares around it and takes the color of the most even one. That washes details away, but keeps edges sharp.",
    tones: "Flat spots of the same color",
  },
  {
    id: "pixels", name: "Large pixels", ink: true,
    marks: { name: "Size of a pixel", min: 2, max: 16, value: 5, format: pixels, pixels: true },
    text: "One color for each square, and only five steps of red, green and blue. An even pattern mixes two steps where the color is in between.",
    tones: "A pattern mixes two colors",
  },
];
