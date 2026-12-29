import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  minimax: 'minimax',
  'minimax-learn': 'minimax',
  'minimax-play': 'minimax',
  'minimax-chess': 'minimax',
  'minimax-sudoku': 'minimax',
});

test('minimax: known games have the known solution', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'minimax', 'minimax');
  await expect(read('row')).toHaveText('25%, 50%, 25%');
  await demo.getByRole('button', { name: 'Rock paper scissors' }).click();
  await expect(read('row')).toHaveText('33%, 33%, 33%');
  await expect(read('value')).toHaveText('0');
  await demo.getByRole('button', { name: 'One sure answer' }).click();
  await expect(read('row')).toHaveText('0%, 100%, 0%');
  await expect(read('value')).toHaveText('+2.000');
});

test('minimax: a drag to the star or the button guarantees the value', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'minimax', 'minimax');
  await expect(read('sure')).toHaveText('−0.550');
  await demo.getByRole('button', { name: 'Best mix' }).click();
  await expect(read('sure')).toHaveText('0');
  await expect(demo).toContainText('This is the best mix');
  await set(demo.getByLabel('You take rock'), '100');
  await expect(read('sure')).toHaveText('−1.000');
});

test('minimax: the table can be edited, also with nonsense', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'minimax', 'minimax');
  for (const cell of await demo.locator('input[type="number"]').all()) await cell.fill('9');
  await expect(read('value')).toHaveText('+9.000');
  await demo.getByLabel('You Rock, other Rock').fill('');
  await expect(read('value')).toHaveText('+9.000');
  await demo.getByLabel('You Rock, other Rock').fill('-99999');
  await expect(read('row')).not.toContainText('NaN');
});

test('minimax-learn: the gap goes to zero', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'minimax', 'minimax-learn');
  await expect.poll(async () => number((await read('rounds').textContent())!.replaceAll(',', '')), { timeout: 20_000 }).toBeGreaterThan(20_000);
  expect(number(await read('gap').textContent())).toBeLessThan(0.1);
  await demo.getByRole('button', { name: 'Pause' }).click();
  const rounds = await read('rounds').textContent();
  await page.waitForTimeout(300);
  await expect(read('rounds')).toHaveText(rounds!);
});

test('minimax-play: a habit costs points against a computer that learns', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'minimax', 'minimax-play');
  await expect(read('rounds')).toHaveText('20');
  expect(number(await read('points').textContent())).toBeLessThan(-12);
  await demo.getByRole('button', { name: 'It plays the best mix' }).click();
  for (let i = 0; i < 10; i++) await demo.getByRole('button', { name: 'Rock 20 times' }).click();
  await expect(read('rounds')).toHaveText('200');
  // The average is zero, and 60 points would be more than four times the usual spread.
  expect(Math.abs(number(await read('points').textContent()))).toBeLessThan(60);
  await demo.getByRole('button', { name: 'Paper', exact: true }).click();
  await expect(demo).toContainText('You took paper');
});

test('minimax-chess and sudoku: alpha-beta prunes nodes and MRV solves puzzles', async ({ page }) => {
  const chess = await openDemo(page, 'minimax', 'minimax-chess');
  expect(number(await chess.read('ab').textContent())).toBeLessThanOrEqual(number(await chess.read('raw').textContent()));
  await chess.demo.getByRole('button', { name: 'AI play best' }).click();
  await expect(chess.read('turn')).toHaveText('Black');

  const sud = await openDemo(page, 'minimax', 'minimax-sudoku');
  await sud.demo.getByRole('button', { name: 'Solve with MRV' }).click();
  await expect(sud.read('status')).toHaveText('SOLVED');
});
