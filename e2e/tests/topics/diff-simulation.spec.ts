import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'diff-simulation': 'diff-simulation',
  'diff-simulation-tape': 'diff-simulation',
  'diff-simulation-bounce': 'diff-simulation',
  'diff-simulation-wall': 'diff-simulation',
  'diff-simulation-friction': 'diff-simulation',
});

test('diff-simulation: the slope hits the target, and finds the wind', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diff-simulation');
  await set(demo.getByRole('slider', { name: /^Target, forward/ }), '20');
  await expect(demo.locator('.caption')).toContainText('lands within a centimeter');
  expect(await read('off').textContent()).toMatch(/mm$/);
  expect(number(await read('throws').textContent())).toBeLessThan(20);
  // At the first throw, far from the target, the tape and small changes agree in five digits.
  await set(demo.getByRole('slider', { name: /^Throw/ }), '0');
  const rows = await demo.locator('tbody tr').filter({ hasText: 'm/s' }).all();
  expect(rows).toHaveLength(3);
  for (const row of rows) {
    const [, tape, changes] = (await row.locator('td').allTextContents()).map(number);
    expect(Math.abs(tape - changes)).toBeLessThan(2e-5);
  }

  await demo.getByRole('button', { name: 'Find the wind' }).click();
  await set(demo.getByRole('slider', { name: /^Wind along/ }), '7');
  await expect(demo.locator('.caption')).toContainText('about the error of the measurement');
  const wind = demo.locator('tbody tr').filter({ hasText: 'Wind along' }).first();
  const [guess, truth] = (await wind.locator('td').allTextContents()).map(number);
  expect(truth).toBe(7);
  expect(Math.abs(guess - truth)).toBeLessThan(0.5);
});

test('diff-simulation-tape: the last step has the slope of every input', async ({ page }) => {
  const { demo } = await openDemo(page, 'diff-simulation', 'diff-simulation-tape');
  await set(demo.getByRole('slider', { name: /^Step/ }), '7');
  await expect(demo.locator('.caption')).toContainText('The pass is over');
  const last = (line: number) => demo.locator('tbody tr').nth(line).locator('td').last().textContent().then(number);
  // x · y + sin x at x = 2 and y = 3.
  expect(await last(0)).toBeCloseTo(3 + Math.cos(2), 2);
  expect(await last(1)).toBe(2);
  await demo.getByRole('button', { name: 'A spring, three steps' }).click();
  await expect(demo.locator('tbody tr')).toHaveCount(19);
});

test('diff-simulation-bounce: two walls have the right slope', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diff-simulation', 'diff-simulation-bounce');
  await expect(read('slope')).toHaveText('1');
  await expect(read('right')).toHaveText('0%');
  for (const name of ['Finds the exact moment', 'Soft wall']) {
    await demo.getByRole('button', { name }).click();
    await drawn(page);
    expect(number(await read('slope').textContent())).toBeCloseTo(-1, 1);
    await expect(read('right')).toHaveText('100%');
  }
  await set(demo.getByRole('slider', { name: /^Softness/ }), '0.04');
  expect(number(await read('right').textContent())).toBeLessThan(60);
});

test('diff-simulation-wall: only the distances lead over the wall', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diff-simulation', 'diff-simulation-wall');
  const end = async () => {
    await set(demo.getByRole('slider', { name: /^Step/ }), '80');
    return number(await read('angle').textContent());
  };
  expect(await end()).toBeLessThan(40);
  await demo.getByRole('button', { name: 'Which throws went far' }).click();
  expect(await end()).toBeGreaterThan(45);
});

test('diff-simulation-friction: optimizes shot speed and recovers friction params', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diff-simulation', 'diff-simulation-friction');
  await drawn(page);
  await expect(read('p1')).toContainText('v₀');
  await demo.getByRole('button', { name: /Identify/ }).click();
  await drawn(page);
  await expect(read('p1')).toContainText('μ =');
  await expect(read('p2')).toContainText('e =');
});
