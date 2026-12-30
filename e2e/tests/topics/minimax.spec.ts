import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  minimax: 'minimax',
  'minimax-learn': 'minimax',
  'minimax-play': 'minimax',
  'alpha-beta': 'alpha-beta',
  sudoku: 'sudoku',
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

test('alpha-beta: skipping keeps the result, and the order of the moves decides how much it saves', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'alpha-beta');
  const finish = async () => {
    const slider = demo.locator('.player input[type=range]');
    await set(slider, (await slider.getAttribute('max'))!);
  };
  await finish();
  await expect(read('value')).toHaveText('7');
  await expect(read('read')).toHaveText('9 of 16');
  await demo.getByRole('button', { name: 'Best move first' }).click();
  await finish();
  await expect(read('value')).toHaveText('7');
  await expect(read('read')).toHaveText('7 of 16');
  await expect(read('least')).toHaveText('7 of 16');
  await demo.getByRole('button', { name: 'Worst move first' }).click();
  await finish();
  await expect(read('read')).toHaveText('16 of 16');
  // The largest number of three minima: 3, 2 and 1.
  await demo.getByLabel('Tree', { exact: true }).selectOption('9');
  await finish();
  await expect(read('value')).toHaveText('3');
  await expect(read('read')).toHaveText('6 of 9');
  await demo.getByRole('button', { name: 'Read everything' }).click();
  await finish();
  await expect(read('value')).toHaveText('3');
  await expect(read('read')).toHaveText('9 of 9');
  await demo.getByLabel('Numbers at the ends').fill('1 2 x');
  await expect(demo.locator('.caption')).toContainText('Type 9 whole numbers');
});

test('alpha-beta-chess: three moves ahead, the knight attacks king and rook', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'alpha-beta', 'alpha-beta-chess');
  await expect(read('best')).toHaveText('d2 to b3');
  await set(demo.getByLabel(/^Moves to look ahead/), '1');
  await expect(read('best')).toHaveText('d2 to e4');
  await demo.getByRole('button', { name: 'Win at once' }).click();
  await set(demo.getByLabel(/^Moves to look ahead/), '3');
  await expect(read('score')).toHaveText('the game');
  for (const turn of ['Black', 'White', '–']) {
    await demo.getByRole('button', { name: 'Make the best move' }).click();
    await expect(read('turn')).toHaveText(turn);
  }
  await expect(demo.locator('.caption')).toContainText('White has taken the king');
  // The board is made of buttons, so the table above, which looks for a canvas, does not have it.
  await page.setViewportSize({ width: 375, height: 800 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
});

test('sudoku: the cell with the fewest digits first needs less work', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sudoku');
  const say = demo.locator('.caption');
  const slider = demo.locator('.player input[type=range]');
  const finish = async () => set(slider, (await slider.getAttribute('max'))!);
  await finish();
  await expect(read('empty')).toHaveText('0');
  await expect(read('back')).toHaveText('0');
  await expect(say).toContainText('Solved: 51 digits');
  const written = async () => (await demo.locator('.bar-value').allTextContents()).map((text) => number(text.replaceAll(',', '')));
  await demo.getByLabel('Puzzle').selectOption('hard');
  const [few, rows] = await written();
  expect(few * 3).toBeLessThan(rows);
  await demo.getByLabel('Puzzle').selectOption('trap');
  await expect(demo.locator('.bar-name').last()).toContainText('gave up');
  // The same digit twice in a row can not be solved.
  await demo.getByLabel('Puzzle').selectOption('easy');
  const canvas = demo.locator('canvas');
  await canvas.click({ position: await cell(canvas, 2) });
  await canvas.press('5');
  await expect(say).toContainText('is there twice');
  await canvas.press('Backspace');
  await set(slider, '0');
  await expect(say).toContainText('30 digits are given');
});

/** The middle of a cell in the first row. */
async function cell(canvas: Locator, column: number) {
  const { width, height } = (await canvas.boundingBox())!;
  const side = (height - 8) / 9;
  return { x: (width - 9 * side) / 2 + (column + 0.5) * side, y: side / 2 };
}
