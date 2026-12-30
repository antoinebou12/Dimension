import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'wind-3d': 'wind', wind: 'wind' });

test('wind-3d: twice the wind is four times the pressure, and the cloth feels it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wind', 'wind-3d');
  const wind = demo.getByRole('slider', { name: 'Wind' });
  const value = async (name: string) => number(await read(name).textContent());
  await set(wind, '10');
  const pressure = await value('pressure');
  await set(wind, '5');
  expect(pressure / (await value('pressure'))).toBeCloseTo(4, 0);
  await expect(async () => expect(await value('flag')).toBeLessThan(3)).toPass();
  await set(wind, '20');
  await expect(async () => expect(await value('flag')).toBeGreaterThan(6)).toPass();
});

test('wind: a storm pushes harder on the foam than calm air', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wind');
  const wind = demo.getByRole('slider', { name: 'Wind' });
  await set(wind, '0');
  await expect(async () => expect(number(await read('foam').textContent())).toBeLessThan(0.1)).toPass();
  await set(wind, '20');
  await expect(async () => expect(number(await read('foam').textContent())).toBeGreaterThan(0.2)).toPass();
});
