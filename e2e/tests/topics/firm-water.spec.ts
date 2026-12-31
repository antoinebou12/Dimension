import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'firm-water': 'firm-water', 'firm-water-step': 'firm-water', 'firm-water-twice': 'firm-water' });

test('firm-water: a long step breaks plain SPH, and the solvers stay firm', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'firm-water');
  await expect(read('plain-error')).toHaveText('exploded', { timeout: 30_000 });
  for (const method of ['iisph', 'dfsph']) {
    expect(number(await read(`${method}-error`).textContent()), method).toBeLessThan(1);
    expect(number(await read(`${method}-rounds`).textContent()), method).toBeGreaterThanOrEqual(1);
  }
  await set(demo.getByRole('slider', { name: /^Length of a step/ }), '1');
  await page.waitForTimeout(1500);
  expect(number(await read('plain-error').textContent())).toBeLessThan(1);
});

test('firm-water-step: DFSPH and IISPH manage longer steps than plain SPH', async ({ page }) => {
  test.setTimeout(180_000);
  const { demo, read } = await openDemo(page, 'firm-water', 'firm-water-step');
  await expect(demo).toHaveAttribute('data-done', 'true', { timeout: 150_000 });
  const longest = async (method: string) => number(await read(`${method}-longest-step`).textContent());
  const plain = await longest('plain');
  expect(plain).toBeLessThanOrEqual(1.5);
  for (const method of ['iisph', 'dfsph']) expect(await longest(method), method).toBeGreaterThanOrEqual(4 * plain);
  // Three rounds are too few to get below 1 %.
  await expect(read('position-longest-step')).toHaveText('–');
  await set(demo.getByRole('slider', { name: /^Squeezed by at most/ }), '5');
  expect(await longest('position')).toBeGreaterThan(4);
});

test('firm-water-twice: the second solver leaves a calmer flow', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'firm-water', 'firm-water-twice');
  await demo.getByRole('button', { name: 'Pause' }).click();
  await demo.getByRole('button', { name: 'Break the dam again' }).click();
  for (let i = 0; i < 25; i++) await demo.getByRole('button', { name: 'One step' }).click();
  const [one, both] = [await read('one-next').textContent(), await read('both-next').textContent()].map(number);
  expect(both).toBeLessThan(one / 2);
  await expect(read('both-rounds')).toContainText('+');
});
