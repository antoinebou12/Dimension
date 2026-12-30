import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ 'uv-mapping': 'uv-mapping', 'uv-mapping-projections': 'uv-mapping', 'uv-mapping-steps': 'uv-mapping' });

test('uv-mapping: only the unwrapped map uses each place once', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'uv-mapping');
  await set(demo.getByRole('slider', { name: 'Unfold' }), '0');
  await expect(read('twice')).toHaveText('0 %');
  expect(number(await read('angles').textContent())).toBeLessThan(1.2);
  await set(demo.getByRole('combobox', { name: 'Map' }), 'planar');
  expect(number(await read('twice').textContent())).toBeGreaterThan(50);
  expect(number(await read('angles').textContent())).toBeGreaterThan(1.5);
  await demo.getByRole('button', { name: 'Cube' }).click();
  await set(demo.getByRole('combobox', { name: 'Map' }), 'unwrap');
  await expect(read('charts')).toHaveText('6');
});

test('uv-mapping: a triangle is found in both pictures, and the model unfolds', async ({ page }) => {
  const { demo } = await openDemo(page, 'uv-mapping');
  await set(demo.getByRole('slider', { name: 'Unfold' }), '0');
  const model = demo.locator('canvas').first();
  const flat = demo.locator('canvas').nth(1);
  const map = () => flat.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const [before, folded] = [await map(), await snapshot(demo)];
  await model.click();
  await expect(demo).toContainText(/Triangle [\d\s]+ of chart/);
  expect(await map()).not.toBe(before);
  await set(demo.getByRole('slider', { name: 'Unfold' }), '100');
  expect(await snapshot(demo)).not.toBe(folded);
});

test('uv-mapping-steps: the charts grow, get flat, and find a place', async ({ page }) => {
  const { demo } = await openDemo(page, 'uv-mapping', 'uv-mapping-steps');
  const step = demo.getByRole('slider', { name: 'Step' });
  const last = async () => set(step, (await step.getAttribute('max'))!);
  await set(step, '0');
  await expect(demo).toContainText('1. Charts');
  await set(step, '9');
  await expect(demo).toContainText('shadow of the largest chart');
  await last();
  await expect(demo).toContainText('3. Pack');
  const charts = async () => number((await demo.locator('.caption').textContent())!.replace(/.*of (\d+) charts.*/, '$1'));
  const few = await charts();
  await set(demo.getByRole('slider', { name: 'Sharpest bend' }), '20');
  await last();
  expect(await charts()).toBeGreaterThan(2 * few);
});
