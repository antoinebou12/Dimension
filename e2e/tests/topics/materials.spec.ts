import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ materials: 'materials', 'materials-ball': 'materials', 'materials-paths': 'materials' });

test('materials: the noise falls, and in the white furnace no material adds or loses light', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'materials');
  const value = async (name: string) => number((await read(name).textContent())!.replace('×', ''));
  await demo.getByRole('button', { name: 'White furnace test' }).click();
  await expect.poll(() => value('paths'), { timeout: 40_000 }).toBeGreaterThan(3);
  const early = await value('noise');
  await expect.poll(() => value('paths'), { timeout: 60_000 }).toBeGreaterThan(20);
  expect(await value('noise')).toBeLessThan(0.7 * early);
  expect(await value('low')).toBeGreaterThan(0.6);
  expect(await value('high')).toBeLessThan(1.4);
});

test('materials-paths: the counted paths agree with Fresnel, and red gets through skin', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'materials', 'materials-paths');
  const value = async (name: string) => number(await read(name).textContent());
  for (const angle of [0, 60, 85]) {
    await set(demo.getByLabel('Angle of the light'), String(angle));
    expect(Math.abs((await value('reflected')) - (await value('formula')))).toBeLessThan(4);
  }
  await set(demo.getByLabel('Angle of the light'), '50');
  await demo.getByLabel('Into the left side').check();
  await drawn(page);
  await expect(demo.locator('.caption')).toContainText('total reflection');

  await demo.getByLabel('Into the left side').uncheck();
  await demo.getByLabel('Material').selectOption('Skin');
  await drawn(page);
  const red = await value('back');
  await demo.getByRole('button', { name: 'Blue light' }).click();
  await drawn(page);
  expect(red).toBeGreaterThan(2 * (await value('back')));
});
