import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ genetic: 'genetic', 'genetic-birth': 'genetic', 'genetic-steering': 'genetic' });

test('genetic: the population comes close to the best backpack', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'genetic', 'genetic');
  const exact = number(await read('exact').textContent());
  await set(demo.getByRole('slider', { name: 'Generations per second' }), '30');
  await expect.poll(async () => number(await read('best').textContent()), { timeout: 15_000 }).toBeGreaterThan(0.95 * exact);
  expect(number(await read('best').textContent())).toBeLessThanOrEqual(exact);
});

test('genetic: without flips, everybody becomes the same', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'genetic', 'genetic');
  await set(demo.getByRole('slider', { name: 'Chance to flip an item' }), '0');
  await set(demo.getByRole('slider', { name: 'Generations per second' }), '30');
  await expect(demo).toContainText(/All members are equal|is the best choice of all/, { timeout: 15_000 });
  await expect(read('same')).toHaveText('40 of 40');
});

test('genetic: one generation at a time', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'genetic', 'genetic');
  await set(demo.getByRole('slider', { name: 'Generations per second' }), '0');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('generation')).toHaveText('0');
  await demo.getByRole('button', { name: 'One generation' }).click();
  await expect(read('generation')).toHaveText('1');
});

test('genetic-birth: the steps lead to a child', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'genetic', 'genetic-birth');
  const step = demo.getByRole('slider', { name: 'Step' });
  await set(step, '0');
  await expect(read('child')).toHaveText('–');
  await set(step, '1');
  await expect(demo).toContainText('One cut at a random place');
  await set(step, '2');
  await expect(demo).toContainText('flipped by chance');
  await set(step, '3');
  await expect(read('child')).toHaveText(/value \d+|\d+ too heavy/);
});

test('genetic-steering: evolves agents across generations', async ({ page }) => {
  const { read } = await openDemo(page, 'genetic', 'genetic-steering');
  await expect.poll(async () => number(await read('gen').textContent()), { timeout: 10_000 }).toBeGreaterThanOrEqual(5);
  await expect(read('reached')).toContainText('/ 48');
});
