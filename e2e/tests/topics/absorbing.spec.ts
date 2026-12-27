import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ absorbing: 'absorbing', 'absorbing-betting': 'absorbing' });

test('absorbing: 39.2 moves on average, by equations and by playing', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'absorbing');
  await expect(read('mean')).toHaveText('39.2');
  await expect(read('half')).toHaveText('32 moves');
  for (let i = 0; i < 5; i++) await demo.getByRole('button', { name: 'Play 1000 games' }).click();
  const played = await read('played').textContent();
  expect(played).toContain('5,000 games');
  // The error of the mean of 5000 games is about 0.4 moves.
  expect(Math.abs(number(played) - 39.2)).toBeLessThan(2.5);
  await demo.getByRole('checkbox', { name: 'Ladders' }).uncheck();
  expect(number(await read('mean').textContent())).toBeGreaterThan(100);
  await demo.getByRole('checkbox', { name: 'Snakes' }).uncheck();
  await expect(read('mean')).toHaveText('33.3');
});

test('absorbing: a piece rolls to the end', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'absorbing');
  const roll = demo.getByRole('button', { name: 'Roll the die' });
  const says = demo.locator('.caption');
  await roll.click();
  await expect(says).toContainText(/^A [1-6]/);
  for (let i = 0; i < 600 && (await read('now').textContent()) !== '0'; i++) await roll.click();
  await expect(says).toContainText('the game is over');
  await expect(read('played')).toContainText('in 1 game');
});

test('absorbing-betting: many small bets lose against one large one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'absorbing', 'absorbing-betting');
  const reach = async () => number(await read('reach').textContent());
  expect(await reach()).toBeCloseTo(5.73, 2);
  await expect(read('once')).toHaveText('48.6%');
  await demo.getByRole('button', { name: 'Fair coin' }).click();
  expect(await reach()).toBe(50);
  await expect(read('rounds')).toHaveText('2,500');
  await set(demo.getByRole('slider', { name: /^Coins/ }), '20');
  expect(await reach()).toBe(20);
  // The start always stays below the goal.
  await set(demo.getByRole('slider', { name: /^Goal/ }), '10');
  expect(await reach()).toBe(90);
});
