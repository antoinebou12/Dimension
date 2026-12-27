import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ kelly: 'kelly', 'kelly-players': 'kelly', 'kelly-guess': 'kelly' });

test('kelly: the best share follows the formula', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kelly', 'kelly');
  await expect(read('best')).toHaveText('20.0%');
  await set(demo.getByLabel('A win pays'), '2');
  await expect(read('best')).toHaveText('40.0%'); // 0.6 − 0.4 / 2
  await set(demo.getByLabel('Chance to win'), '30');
  await expect(read('best')).toHaveText('0.0%');
  await expect(demo).toContainText('not in your favor');
});

test('kelly: too much at stake shrinks the money of a good bet', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kelly', 'kelly');
  const stake = demo.getByLabel('Your stake');
  await set(stake, '20');
  await expect(demo).toContainText('This is the peak');
  // 100 · (1.2^0.6 · 0.8^0.4)^100 = 749.
  expect(number(await read('typical').textContent())).toBeCloseTo(749, -1);
  await set(stake, '100');
  await expect(read('growth')).toHaveText('−100%');
  await expect(read('typical')).toHaveText('0');
  await stake.press('Home');
  await expect(read('typical')).toHaveText('100');
});

test('kelly: a drag moves the stake', async ({ page }) => {
  const { demo } = await openDemo(page, 'kelly', 'kelly');
  const box = (await demo.locator('canvas').boundingBox())!;
  // The curve is so deep at a stake of 100% that the dot waits at the edge.
  await set(demo.getByLabel('Your stake'), '0');
  const x = (share: number) => box.x + 56 + share * (box.width - 72);
  const y = box.y + 26 + (box.height - 66) / 2;
  await page.mouse.move(x(0), y);
  await page.mouse.down();
  await page.mouse.move(x(0.3), y, { steps: 4 });
  await page.mouse.up();
  await expect(demo.getByLabel('Your stake')).toHaveValue(/^(29|30|31)$/);
});

test('kelly-players: the median tells another story than the average', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kelly', 'kelly-players');
  const less = async (group: number) => number(await read(`below-${group}`).textContent());
  await expect.poll(() => less(2)).toBeGreaterThan(40);
  expect(await less(0)).toBeLessThan(10);
  const half = async (group: number) => number(await read(`half-${group}`).textContent());
  expect(await half(0)).toBeLessThan(await half(1));
  expect(await half(1)).toBeLessThan(await half(2));
  const before = await snapshot(demo);
  await demo.getByRole('button', { name: 'Other players' }).click();
  await expect.poll(() => snapshot(demo)).not.toBe(before);
});

test('kelly-guess: a guess that is too high turns growth into loss', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kelly', 'kelly-guess');
  await expect(read('stake')).toHaveText('24.0%');
  expect(number(await read('full').textContent())).toBeLessThan(0);
  expect(number(await read('half').textContent())).toBeGreaterThan(0);
  await set(demo.getByLabel('You believe'), '55');
  await expect(read('full')).toHaveText('+0.50%');
  await expect(demo).toContainText('Your guess is right');
  await set(demo.getByLabel('You believe'), '99');
  await expect(demo).toContainText('far too high');
});
