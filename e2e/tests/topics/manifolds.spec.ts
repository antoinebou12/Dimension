import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'contact-clustering': 'contact-clustering',
  'contact-reduction': 'contact-reduction',
  'contact-reduction-sim': 'contact-reduction',
  islands: 'islands',
});

test('contact-clustering: tightening normal angle splits faces into separate patches', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'contact-clustering');
  await set(demo.getByLabel(/Max normal angle/), '120');
  await set(demo.getByLabel(/Max distance/), '180');
  await drawn(page);
  const merged = number(await read('patches').textContent());

  await set(demo.getByLabel(/Max normal angle/), '20');
  await set(demo.getByLabel(/Max distance/), '65');
  await drawn(page);
  const split = number(await read('patches').textContent());
  expect(split).toBeGreaterThan(merged);
  const toggle = demo.getByLabel(/Show object/);
  await expect(toggle).toBeChecked();
  await toggle.uncheck();
  await drawn(page);
  await toggle.check();
});

test('contact-reduction: retains 4-point support quad inside hull', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'contact-reduction');
  const kept = (await read('kept').textContent())!;
  expect(kept.startsWith('4 /')).toBe(true);
  expect(number(await read('retained').textContent())).toBeGreaterThan(50);
  await expect(read('stable')).toContainText('Stable');
});

test('islands: static-floor merge bug collapses independent stacks into one island', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'islands');
  await drawn(page);
  const normal = number(await read('islands').textContent());
  expect(normal).toBeGreaterThanOrEqual(3);

  await demo.getByLabel(/Merge through static floor/).check();
  await page.waitForTimeout(250);
  const merged = number(await read('islands').textContent());
  expect(merged).toBe(1);
});

test('contact-reduction-sim: runs live with <= 4 reduced rows vs >= 12 raw rows', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'contact-reduction', 'contact-reduction-sim');
  await expect.poll(async () => number(await read('raw').textContent()), { timeout: 10_000 }).toBeGreaterThanOrEqual(12);
  const redRows = number(await read('reduced').textContent());
  expect(redRows).toBeLessThanOrEqual(4);
  expect(number(await read('saved').textContent())).toBeGreaterThan(60);
  await demo.getByRole('button', { name: 'Ramp slide' }).click();
  await drawn(page);
  await expect(read('saved')).toContainText('%');
});

test('islands: switches layouts to domino wave and towers', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'islands');
  await demo.getByRole('button', { name: 'Domino wave' }).click();
  await drawn(page);
  expect(number(await read('islands').textContent())).toBe(5);
  await demo.getByRole('button', { name: '4 towers' }).click();
  await drawn(page);
  expect(number(await read('islands').textContent())).toBe(4);
});
