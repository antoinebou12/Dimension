import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'dithering-steps': 'dithering', dithering: 'dithering', 'dithering-live': 'dithering' });

test('dithering-steps: the neighbors get the fraction, and the light stays', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dithering', 'dithering-steps');
  const light = async (name: string) => number(await read(name).textContent());
  await set(demo.getByRole('slider', { name: 'Pixel' }), '3');
  const [wanted, chosen, error] = await Promise.all(['wanted', 'chosen', 'error'].map(light));
  expect(Math.abs(wanted - chosen - error)).toBeLessThan(0.6);
  // Only the pixel at the border has lost a little.
  expect(Math.abs((await light('now')) - (await light('start')))).toBeLessThan(0.1);

  await set(demo.getByRole('slider', { name: 'Pixel' }), '40');
  expect(Math.abs((await light('now')) - (await light('start')))).toBeLessThan(2);
});

test('dithering: dots beat bands, and all pixels are equal squares', async ({ page }) => {
  for (const width of [1280, 375]) {
    await page.setViewportSize({ width, height: 900 });
    const { demo, read } = await openDemo(page, 'dithering');
    await set(demo.getByLabel('Colors', { exact: true }), 'rgb');
    const error = async (method: string) => number(await read(method).textContent());
    const bands = await error('closest');
    for (const method of ['bayer8', 'blue', 'gradient', 'floyd', 'jarvis']) expect(await error(method)).toBeLessThan(bands);

    const scales = await demo.locator('canvas').evaluateAll((all) => all.map((el) => {
      const canvas = el as HTMLCanvasElement;
      const box = canvas.getBoundingClientRect();
      return [box.width / canvas.width, box.height / canvas.height].map((v) => v * devicePixelRatio);
    }));
    for (const [across, down] of scales) {
      expect(across).toBeCloseTo(down, 3);
      expect(across).toBeCloseTo(Math.round(across), 3);
    }
  }

  const { demo, read } = await openDemo(page, 'dithering', 'dithering-live');
  await set(demo.getByLabel('Levels per color'), '2');
  await drawn(page);
  const colors = number(await read('colors').textContent());
  expect(colors).toBeGreaterThan(3);
  expect(colors).toBeLessThanOrEqual(8);
});
