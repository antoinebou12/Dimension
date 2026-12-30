import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'restitution-3d': 'restitution', restitution: 'restitution' });

test('restitution-3d: on a painted floor, each hit leaves e² of the height', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'restitution', 'restitution-3d');
  await set(demo.getByLabel('Paint with e'), '0.7');
  await demo.getByRole('button', { name: 'Paint the whole floor' }).click();
  await demo.getByRole('button', { name: 'Drop again' }).click();
  for (const hits of [1, 2]) {
    await expect(read('hits')).toHaveText(String(hits));
    expect(number(await read('restitution').textContent())).toBe(0.7);
    expect(number(await read('share').textContent())).toBeCloseTo(100 * 0.49 ** hits, 0);
  }
});

test('restitution: a floor with e = 1 keeps all energy, and one with e = 0 takes it at once', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'restitution');
  const drop = async (e: string) => {
    await set(demo.getByLabel('Paint with e'), e);
    await demo.getByRole('button', { name: 'Paint the whole floor' }).click();
    await demo.getByRole('button', { name: 'Drop again' }).click();
    await expect(async () => expect(number(await read('hits').textContent())).toBeGreaterThan(0)).toPass();
    await drawn(page);
    return number(await read('share').textContent());
  };
  expect(await drop('1')).toBe(100);
  expect(await drop('0')).toBe(0);
});
