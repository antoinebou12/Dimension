import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'noise-colors': 'noise-colors', 'noise-dice': 'noise-colors' });

test('noise-colors: every color has its own slope', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'noise-colors');
  for (const [name, slope] of [['Brown', -6], ['Pink', -3], ['White', 0], ['Blue', 3], ['Violet', 6]] as const) {
    await demo.getByRole('button', { name, exact: true }).click();
    await expect.poll(async () => Math.abs(number(await read('slope').textContent()) - slope)).toBeLessThan(0.4);
  }
  await expect(read('times')).toHaveText(/^(3\.9|4\.0) × the power$/);
});

test('noise-colors: the sound can be played', async ({ page }) => {
  await page.addInitScript(() => {
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      (window as unknown as { heard: number }).heard = this.buffer!.duration;
      return start.apply(this, args);
    };
  });
  const { demo } = await openDemo(page, 'noise-colors');
  await demo.getByRole('button', { name: 'Listen' }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as { heard: number }).heard)).toBeCloseTo(3, 1);
});

test('noise-dice: one die rolls in each step, and the sum is right', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'noise-colors', 'noise-dice');
  const step = demo.getByRole('slider', { name: /^Step/ });
  await set(step, '0');
  await expect(demo).toContainText('all five dice have rolled once');
  let before = number(await read('sum').textContent());
  for (const [at, die] of [[1, 'first'], [2, 'second'], [3, 'first'], [4, 'third'], [5, 'first'], [6, 'second'], [7, 'first'], [8, 'fourth']] as const) {
    await set(step, String(at));
    await expect(demo).toContainText(`Step ${at}: the ${die} die rolls`);
    const sum = number(await read('sum').textContent());
    await expect(demo).toContainText(`from ${before} to ${sum}`);
    expect(Math.abs(sum - before)).toBeLessThan(6);
    before = sum;
  }
  await set(step, '31');
  await expect(read('rolls')).toHaveText('31');
  await expect(read('all')).toHaveText('155');
  const picture = await snapshot(demo);
  await demo.getByRole('button', { name: 'Other dice' }).click();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(picture);
});
