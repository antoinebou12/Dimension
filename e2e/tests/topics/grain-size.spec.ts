import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'grain-size': 'grain-size', 'grain-size-packing': 'grain-size', 'grain-size-silo': 'grain-size' });

test('grain-size: the large grains rise in the shaken box', async ({ page }) => {
  test.slow();
  const { read } = await openDemo(page, 'grain-size');
  const climb = async () => number(await read('climb').textContent());
  await expect.poll(climb, { timeout: 60_000 }).toBeGreaterThan(20);
});

test('grain-size-silo: larger grains flow less and cost less', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'grain-size', 'grain-size-silo');
  const size = demo.getByRole('slider', { name: /^Width of a grain/ });
  const law = async () => number(await read('law').textContent());
  const grains = async () => number(await read('grains').textContent());
  const first = await grains();
  await set(size, '10');
  await expect.poll(grains).toBeGreaterThan(first);
  const [flow, count] = [await law(), await grains()];
  await set(size, '20');
  await expect.poll(law).toBeLessThan(0.8 * flow);
  await expect.poll(async () => count / (await grains())).toBeGreaterThan(3);
  // The steps get longer with the size, so there are half as many.
  await expect.poll(async () => number(await read('steps').textContent())).toBeLessThan(5000);
});

test('grain-size-packing: large grains alone cover less than nine tenths', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'grain-size', 'grain-size-packing');
  await set(demo.getByRole('slider', { name: /^Share of the small grains/ }), '0');
  await expect(read('density')).toContainText('%', { timeout: 60_000 });
  const density = number(await read('density').textContent());
  expect(density).toBeGreaterThan(82);
  expect(density).toBeLessThan(91);
});
