import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'contact-clustering': 'contact-clustering',
  'contact-reduction': 'contact-reduction',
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
