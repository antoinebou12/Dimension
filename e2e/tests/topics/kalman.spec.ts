import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ kalman: 'kalman', 'kalman-track': 'kalman' });

test('kalman: the mix is narrower than both, and the gain follows the widths', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kalman');
  const step = demo.getByRole('slider', { name: /^Step/ });
  await step.fill('2');
  await drawn(page);
  const value = async (name: string) => number(await read(name).textContent());
  // Widths of 1.5 and 0.8: the gain is 1.5² / (1.5² + 0.8²), and the rest of the variance stays.
  expect(await value('guess')).toBe(1.5);
  expect(await value('gain')).toBe(78);
  expect(await value('result')).toBe(0.71);
  await expect(demo).toContainText('closer to the measurement');
  await set(demo.getByRole('slider', { name: /^Error of a measurement/ }), '2.5');
  expect(await value('gain')).toBe(26);
  await expect(demo).toContainText('closer to the guess');
  // The next guess is wider again.
  const narrow = await value('result');
  await step.fill('3');
  await drawn(page);
  expect(await value('guess')).toBeGreaterThan(narrow);
});

test('kalman: the measurement can be moved with the keyboard', async ({ page }) => {
  const { demo } = await openDemo(page, 'kalman');
  await demo.getByRole('slider', { name: /^Step/ }).fill('1');
  await drawn(page);
  const says = async () => number((await demo.locator('.caption').textContent())!.replace('The sensor says ', ''));
  const before = await says();
  await demo.locator('canvas').first().press('ArrowRight');
  await expect.poll(says).toBeCloseTo(before + 0.1, 1);
});

test('kalman-track: the filter beats every simple mean on the path', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kalman', 'kalman-track');
  const errors = async () => {
    await drawn(page);
    return (await demo.locator('.bar-value').allTextContents()).map(number);
  };
  const [raw, , filter] = await errors();
  expect(filter).toBeLessThan(0.75 * raw);
  const length = demo.getByRole('slider', { name: /^Simple mean/ });
  for (const count of ['1', '2', '3', '5', '10', '20']) {
    await set(length, count);
    const [, mean, best] = await errors();
    expect(mean, count).toBeGreaterThan(best);
  }
  expect(number(await read('inside').textContent())).toBeGreaterThan(70);
  // Far too much trust in the model.
  await set(demo.getByRole('slider', { name: /^Pushes/ }), '-0.8');
  await expect(demo).toContainText('trusts its model too much');
  expect(number(await read('inside').textContent())).toBeLessThan(20);
});

test('kalman-track: a covered sensor and the hand of the reader', async ({ page }) => {
  const { demo } = await openDemo(page, 'kalman', 'kalman-track');
  await demo.getByRole('checkbox', { name: 'Cover the sensor' }).check();
  await expect(demo).toContainText('No measurement arrives');
  await demo.getByRole('checkbox', { name: 'Cover the sensor' }).uncheck();
  const canvas = demo.locator('canvas').first();
  await canvas.press('ArrowRight');
  await expect(demo.getByRole('button', { name: 'You move it' })).toHaveAttribute('aria-pressed', 'true');
  await expect(demo).toContainText('The filter starts');
});
