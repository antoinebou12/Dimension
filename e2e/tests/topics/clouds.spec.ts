import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ clouds: 'clouds', 'clouds-ray': 'clouds' });

test('clouds: the sky moves, and each part of the light changes it', async ({ page }) => {
  const { demo } = await openDemo(page, 'clouds');
  const first = await snapshot(demo);
  await expect.poll(() => snapshot(demo)).not.toBe(first);
  await set(demo.getByLabel('Wind'), '0');
  await expect.poll(async () => (await snapshot(demo)) === (await snapshot(demo))).toBe(true);
  for (const name of ['Shadow inside', 'Light goes on']) {
    const before = await snapshot(demo);
    await demo.getByLabel(name).uncheck();
    await expect.poll(() => snapshot(demo)).not.toBe(before);
  }
});

test('clouds-ray: more water lets less light through', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'clouds', 'clouds-ray');
  const left = () => read('left').textContent().then(number);
  await set(demo.getByLabel('Water in the cloud'), '1');
  const thin = await left();
  await set(demo.getByLabel('Water in the cloud'), '40');
  expect(await left()).toBeLessThan(thin);
  await set(demo.getByLabel('Clouds in the sky'), '0');
  expect(await left()).toBe(100);
});
