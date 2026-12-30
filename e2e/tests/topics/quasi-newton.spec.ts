import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'quasi-newton': 'quasi-newton', 'quasi-newton-wolfe': 'quasi-newton', 'quasi-newton-chain': 'quasi-newton' });

test('quasi-newton: the learned curvature gets close to the true one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'quasi-newton');
  await expect(read('match')).toHaveText('nothing learned yet');
  await demo.getByRole('slider', { name: 'Step' }).press('End');
  await expect(demo).toContainText('Arrived');
  const [least, most] = (await read('match').textContent())!.match(/[\d.]+/g)!.map(Number);
  expect(least).toBeGreaterThan(0.75);
  expect(most).toBeLessThan(1.25);
  expect(number(await read('far').textContent())).toBeLessThan(1e-6);
});

test('quasi-newton-wolfe: a step is good if it is neither too short nor too long', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'quasi-newton', 'quasi-newton-wolfe');
  const length = demo.getByLabel('Length of the step');
  await set(length, '0.2');
  await expect(read('fall')).toHaveText('yes');
  await expect(read('flat')).toHaveText('no');
  await expect(demo).toContainText('learns nothing');
  await set(length, '1.55');
  await expect(read('flat')).toHaveText('yes');
  await expect(demo).toContainText('Both conditions hold');
  await set(length, '4.6');
  await expect(read('flat')).toHaveText('no');
});

test('quasi-newton-chain: a memory of a few steps is almost as good as the whole table', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'quasi-newton', 'quasi-newton-chain');
  const count = async (value: string) => Number((await read(value).textContent())!.replace(/\D/g, ''));
  expect(await count('newton-steps')).toBeLessThan(await count('bfgs-steps'));
  expect(await count('few-asked')).toBeLessThan(2 * (await count('bfgs-asked')));
  expect(await count('downhill-asked')).toBeGreaterThan(10 * (await count('few-asked')));
  expect(await count('few-kept')).toBeLessThan(await count('bfgs-kept'));
  const before = await count('few-asked');
  await set(demo.getByLabel('Steps that L-BFGS remembers'), '1');
  expect(await count('few-asked')).not.toBe(before);
});
