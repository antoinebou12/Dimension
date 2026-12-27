import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ rolling: 'rolling', 'rolling-pressure': 'rolling' });

test('rolling: the ball rolls eleven times as far as the block slides', async ({ page }) => {
  const { read } = await openDemo(page, 'rolling', 'rolling');
  await expect(read('state')).toHaveText('stands still', { timeout: 20_000 });
  await expect(read('wheel')).toHaveText('5.71 m');
  await expect(read('block')).toHaveText('0.51 m');
  await expect(read('heat')).toHaveText('100.0 %');
});

test('rolling: without spin, the shape decides how much speed is left', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rolling', 'rolling');
  await demo.getByRole('button', { name: 'Thrown without spin' }).click();
  await expect(read('state')).toHaveText('slips');
  await expect(read('state')).toHaveText('rolls');
  for (const name of ['speed', 'rim']) await expect(read(name)).toHaveText('2.50 m/s');
  await expect(read('heat')).toHaveText('28.6 %');
  await set(demo.getByLabel('Shape'), 'ring');
  await expect(read('state')).toHaveText('rolls');
  await expect(read('speed')).toHaveText('1.75 m/s');
  await expect(read('heat')).toHaveText('50.0 %');
});

test('rolling: the slope decides between standing still, rolling and slipping', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rolling', 'rolling');
  await set(demo.getByLabel('First speed'), '0');
  await set(demo.getByLabel('Rolling coefficient'), '0.05');
  await set(demo.getByLabel('Grip'), '0.2');
  // 2.9° and 29.9° for the ball.
  for (const [slope, state] of [['2.5', 'stands still'], ['3', 'rolls'], ['29.5', 'rolls'], ['30.5', 'slips']]) {
    await set(demo.getByLabel('Slope'), slope);
    await expect(read('state')).toHaveText(state);
  }
  await expect(demo).toContainText('stands still below 2.9° and slips above 29.9°');
  // A wheel that slips is as fast as the block. Both ways are from the same moment.
  const ways = await demo.locator('[data-value="wheel"], [data-value="block"]').allTextContents();
  expect(ways[0]).toBe(ways[1]);
});

test('rolling: a track that tilts slowly lets the wheel go', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rolling', 'rolling');
  await demo.getByRole('button', { name: 'Tilt slowly' }).click();
  await expect(read('state')).toHaveText('stands still');
  await expect(read('state')).toHaveText('rolls', { timeout: 15_000 });
  expect(Number(await demo.getByLabel('Slope').inputValue())).toBe(3);
  await expect(read('block')).toHaveText('0.00 m');
});

test('rolling-pressure: the shift makes a moment, and a large wheel has less of it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'rolling', 'rolling-pressure');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByLabel('Load'), '400');
  await set(demo.getByLabel('Radius of the wheel'), '0.2');
  expect(Math.abs((await value('moment')) / (((await value('shift')) / 1000) * 400) - 1)).toBeLessThan(0.01);
  expect(Math.abs((await value('force')) / ((await value('moment')) / 0.2) - 1)).toBeLessThan(0.01);
  const before = await value('coefficient');
  await set(demo.getByLabel('Radius of the wheel'), '0.4');
  expect((await value('coefficient')) / before).toBeLessThan(0.7);
  await set(demo.getByLabel('Work that the mat keeps'), '0');
  await expect(read('shift')).toHaveText('0 mm');
  await expect(read('force')).toHaveText('0 N');
});
