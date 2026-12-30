import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'fracture-2d': 'fracture',
  'fracture-shear': 'fracture',
  'fracture-hit': 'fracture',
});

test('fracture: switches between load modes and updates bonds', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fracture', 'fracture-2d');
  await demo.getByRole('button', { name: 'Sideways shear' }).click();
  await drawn(page);
  await expect(read('broken')).toContainText('/');
  await expect(demo.locator('.caption')).toContainText('sideways');

  await demo.getByRole('button', { name: 'Notched plate' }).click();
  await drawn(page);
  await expect(demo.locator('.caption')).toContainText('notch');

  await demo.getByRole('button', { name: 'Shatter drop' }).click();
  await drawn(page);
  await expect(demo.locator('.caption')).toContainText('drops freely');
});

test('fracture-hit: only a hard hit breaks the solid', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'fracture', 'fracture-hit');
  await set(demo.getByRole('slider', { name: /^Strength/ }), '8');
  await set(demo.getByRole('slider', { name: /^Speed of the ball/ }), '2');
  await expect.poll(async () => number(await read('hit').textContent())).toBeGreaterThan(0);
  await expect(read('count')).toHaveText('1');
  await set(demo.getByRole('slider', { name: /^Strength/ }), '2');
  await set(demo.getByRole('slider', { name: /^Speed of the ball/ }), '20');
  await expect.poll(async () => number(await read('count').textContent())).toBeGreaterThan(8);
  await expect(read('volume')).toHaveText('100.0 %');
  await expect(demo).toContainText('Each piece has its own mass');
});
