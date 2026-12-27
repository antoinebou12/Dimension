import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ proximal: 'proximal', 'proximal-spikes': 'proximal' });

test('proximal: a price makes numbers exactly 0', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'proximal');
  await set(demo.getByRole('slider', { name: /^Half step/ }), '30');
  await expect(read('best')).toHaveText(/, 0\)$/);
  await expect(read('found')).toHaveText(/, 0\)$/);
  const price = demo.getByRole('slider', { name: /^Price/ });
  await set(price, '0');
  await expect(read('best')).toHaveText('(2.1, 0.5)');
  await set(price, '4');
  await expect(read('best')).toHaveText('(0, 0)');
});

test('proximal: a wall is the way back to the closest point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'proximal');
  const point = async () => (await read('best').textContent())!.replace(/[()]/g, '').split(', ').map(number);
  await demo.getByRole('button', { name: 'A box' }).click();
  expect((await point())[0]).toBe(1.1);
  await demo.getByRole('button', { name: 'A circle' }).click();
  const [x, y] = await point();
  expect(Math.hypot(x, y)).toBeCloseTo(1.4, 2);
});

test('proximal-spikes: few places stay in use, and only with the second half', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'proximal', 'proximal-spikes');
  await set(demo.getByRole('slider', { name: /^Step/ }), '300');
  const used = async () => number(await read('used').textContent());
  await expect(read('real')).toHaveText('6');
  expect(await used()).toBeGreaterThanOrEqual(6);
  expect(await used()).toBeLessThan(20);
  await demo.getByRole('button', { name: 'Walk over the kinks' }).click();
  await expect.poll(used).toBeGreaterThan(100);
  await demo.getByRole('button', { name: 'Fast' }).click();
  await set(demo.getByRole('slider', { name: /^Price/ }), '0');
  expect(await used()).toBeGreaterThan(100);
});
