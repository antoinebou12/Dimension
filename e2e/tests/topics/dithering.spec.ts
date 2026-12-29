import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ dithering: 'dithering' });

test('dithering: switches methods and reduces low-pass error below threshold', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dithering');
  await set(demo.getByLabel('Quantization levels'), '2');
  const error = async (method: string) => {
    await demo.getByRole('button', { name: method }).click();
    await drawn(page);
    return number(await read('lowpass').textContent());
  };
  const threshold = await error('Threshold (none)');
  for (const method of ['Floyd-Steinberg', 'Fractional IGN']) {
    expect(await error(method)).toBeLessThan(threshold);
  }
});

test('dithering: the ball is round, and all pixels are equal squares', async ({ page }) => {
  for (const width of [1280, 375]) {
    await page.setViewportSize({ width, height: 900 });
    const { demo } = await openDemo(page, 'dithering');
    const scales = await demo.locator('canvas').evaluateAll((all) => all.map((el) => {
      const canvas = el as HTMLCanvasElement;
      const box = canvas.getBoundingClientRect();
      return [box.width / canvas.width, box.height / canvas.height].map((v) => v * devicePixelRatio);
    }));
    for (const [across, down] of scales) {
      expect(across).toBeCloseTo(down, 3);
      expect(across).toBeCloseTo(Math.round(across), 3);
    }
    // The ball is where the picture differs from its background, which only depends on the place.
    const [wide, high] = await demo.locator('canvas').first().evaluate((el: HTMLCanvasElement) => {
      const { width: w, height: h } = el;
      const { data } = el.getContext('2d')!.getImageData(0, 0, w, h);
      const isBall = (x: number, y: number) => {
        const [u, v] = [(x + 0.5) / w, (y + 0.5) / h];
        const back = 255 * 1.06 * (0.08 + 0.36 * u + 0.16 * (1 - v));
        return v < 0.8 && Math.abs(data[4 * (y * w + x) + 2] - back) > 2;
      };
      const extent = (size: number, test: (i: number) => boolean) => {
        const hits = Array.from({ length: size }, (_, i) => i).filter(test);
        return hits.at(-1)! - hits[0] + 1;
      };
      return [extent(w, (x) => isBall(x, Math.floor(0.4 * h))), extent(h, (y) => isBall(w >> 1, y))];
    });
    expect(wide).toBeGreaterThan(30);
    expect(Math.abs(wide - high)).toBeLessThanOrEqual(1);
  }
});
