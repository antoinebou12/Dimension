import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ 'decal-wear': 'decal-wear', 'decal-wear-proof': 'decal-wear', 'decal-wear-place': 'decal-wear' });

test('decal-wear: the block takes the paint from the peaks first', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'decal-wear');
  await expect.poll(async () => number(await read('bare').textContent()), { timeout: 20_000 }).toBeGreaterThan(1);
  await demo.getByRole('button', { name: 'Pause' }).click();
  // Only a small part of the block touches, and more load needs more of it.
  const share = async () => number(await read('share').textContent());
  await set(demo.getByRole('slider', { name: 'Load' }), '10');
  const light = await share();
  await set(demo.getByRole('slider', { name: 'Load' }), '40');
  expect(await share()).toBeGreaterThan(2 * light);
  expect(await share()).toBeLessThan(40);
  await demo.getByRole('button', { name: 'Paint it again' }).click();
  await expect(read('bare')).toHaveText('0 %');
});

test('decal-wear-proof: the real wear passes the checks, and the control does not', async ({ page }) => {
  const { demo } = await openDemo(page, 'decal-wear', 'decal-wear-proof');
  const check = (name: string) => demo.locator(`[data-check="${name}"]`);
  for (const name of ['law', 'odd', 'area']) await expect(check(name)).toHaveAttribute('data-right', 'yes');
  await demo.getByRole('button', { name: 'Other peaks' }).click();
  for (const name of ['law', 'odd', 'area']) await expect(check(name)).toHaveAttribute('data-right', 'yes');
  await demo.getByRole('button', { name: 'Control' }).click();
  await expect(check('odd')).toHaveAttribute('data-right', 'no');
  await expect(check('area')).toHaveAttribute('data-right', 'no');
  await expect(check('law')).toHaveAttribute('data-right', 'yes');
});

test('decal-wear-place: a click moves the sticker, and the box decides what it hits', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'decal-wear', 'decal-wear-place');
  const pieces = async () => number(await read('pieces').textContent());
  const small = await pieces();
  await set(demo.getByRole('slider', { name: 'Size' }), '0.7');
  expect(await pieces()).toBeGreaterThan(1.5 * small);
  const before = await snapshot(demo);
  const canvas = demo.locator('canvas').first();
  const box = (await canvas.boundingBox())!;
  await canvas.click({ position: { x: 0.42 * box.width, y: 0.6 * box.height } });
  await expect.poll(() => snapshot(demo)).not.toBe(before);
});
