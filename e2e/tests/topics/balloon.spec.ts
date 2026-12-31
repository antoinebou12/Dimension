import { test, expect } from '@playwright/test';
import { demos, number, openDemo } from '../pages';

demos({ balloon: 'balloon', 'balloon-pair': 'balloon' });

test('balloon: the plate feels the pressure times the area', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'balloon');
  const value = async (id: string) => number(await read(id).textContent());
  await expect.poll(() => value('volume')).toBeGreaterThan(3.3);
  const free = await value('pressure');
  await demo.getByRole('slider', { name: 'Height of the plate' }).fill('11');
  await expect.poll(() => value('force')).toBeGreaterThan(5);
  await expect(demo.locator('.caption')).toContainText('a tire carries a car');
  await expect.poll(async () => (await value('force')) / (await value('product'))).toBeLessThan(1.35);
  expect(await value('pressure')).toBeGreaterThan(free);
});

test('balloon-pair: the small balloon blows up the large one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'balloon', 'balloon-pair');
  const pressure = async (id: string) => number(await read(id).textContent());
  expect(await pressure('first')).toBeGreaterThan(await pressure('second'));
  await demo.getByRole('checkbox', { name: 'Open the valve' }).check();
  await expect(demo.locator('.caption')).toContainText('rest at different sizes', { timeout: 20000 });
  expect(await pressure('first')).toBeCloseTo(await pressure('second'), 1);
});
