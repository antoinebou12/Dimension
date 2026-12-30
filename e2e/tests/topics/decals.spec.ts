import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ decals: 'decals', 'decals-section': 'decals' });

test('decals: a click puts one on the wall, and both ways give the same picture', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'decals');
  const value = async (name: string) => number(await read(name).textContent());
  const canvas = demo.locator('canvas').first();
  // Compares in the page, because sending all pixels takes long.
  const changed = () => canvas.evaluate((el: HTMLCanvasElement & { before?: Uint8ClampedArray }) => {
    const { data } = el.getContext('2d')!.getImageData(0, 0, el.width, el.height);
    const old = el.before ?? data;
    el.before = data;
    return data.filter((v, i) => Math.abs(v - old[i]) > 40).length / data.length;
  });
  const before = await value('decals');
  const box = (await canvas.boundingBox())!;
  await canvas.click({ position: { x: 0.68 * box.width, y: 0.2 * box.height } });
  await drawn(page);
  expect(await value('decals')).toBe(before + 1);
  // On a flat wall, the pieces are as large as the picture.
  const areas = (await read('area').textContent())!.match(/[\d.]+/g)!.map(Number);
  expect(areas[0]).toBeCloseTo(areas[1], 2);
  expect(await value('pieces')).toBeGreaterThan(await value('touched'));

  await demo.getByLabel('Show the box').uncheck();
  await drawn(page);
  await changed();
  await demo.getByRole('button', { name: 'Mesh of clipped triangles' }).click();
  await demo.getByLabel('Show the triangles').uncheck();
  await drawn(page);
  expect(await changed()).toBeLessThan(0.01);

  await demo.getByRole('button', { name: 'Take back' }).click();
  expect(await value('decals')).toBe(before);
  await drawn(page);
  expect(await changed()).toBeGreaterThan(0.001);
});

test('decals-section: stripes get 1 / cos times as long, until the fade removes them', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'decals', 'decals-section');
  const value = async (name: string) => number((await read(name).textContent())!.replace('×', ''));
  for (const angle of [30, 60, 80]) {
    await set(demo.getByLabel('Steepness of the side'), String(angle));
    const exact = 1 / Math.cos((angle * Math.PI) / 180);
    expect(Math.abs((await value('stretch')) - exact)).toBeLessThan(0.01 * exact);
    expect(await value('left')).toBe(100);
  }
  await demo.getByLabel('Fade with the angle').check();
  await drawn(page);
  expect(await value('left')).toBe(0);
  expect(await value('stretch')).toBe(1);
});
