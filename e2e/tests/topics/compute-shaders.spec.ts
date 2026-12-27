import { test, expect } from '@playwright/test';
import { demos, openDemo, set } from '../pages';

demos({ 'compute-shaders': 'compute-shaders', 'compute-sum': 'compute-shaders' });

test('compute-shaders: larger groups read less, and they save nothing without a blur', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'compute-shaders');
  const reads = async (name: string) => Number((await read(name).textContent())!.replace(/,/g, ''));
  let before = Infinity;
  for (const size of ['2', '4', '8', '16']) {
    await set(demo.getByLabel('Workers in a group'), size);
    const now = await reads('groups');
    expect(now).toBeLessThan(before);
    before = now;
  }
  const alone = await reads('alone');
  await set(demo.getByLabel('How far the blur reaches'), '0');
  expect(await reads('groups')).toBe(await reads('alone'));
  expect(await reads('alone')).toBe(80 * 48);
  await set(demo.getByLabel('How far the blur reaches'), '2');
  expect(await reads('alone')).toBe(alone);
});

test('compute-sum: rounds grow much more slowly than the numbers', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'compute-shaders', 'compute-sum');
  for (const [count, rounds, sum] of [['16', '4', '75'], ['9', '4', '45'], ['8', '3', '39'], ['2', '1', '11']]) {
    await set(demo.getByRole('slider', { name: /^Numbers/ }), count);
    await expect(read('rounds')).toHaveText(rounds);
    await expect(read('sum')).toHaveText(sum);
    await expect(read('alone')).toHaveText(String(Number(count) - 1));
  }
});
