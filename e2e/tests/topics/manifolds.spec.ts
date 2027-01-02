import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'contact-reduction': 'contact-reduction',
  'contact-reduction-2d': 'contact-reduction',
  'contact-reduction-pile': 'contact-reduction',
  'contact-clustering': 'contact-clustering',
  'contact-clustering-3d': 'contact-clustering',
  islands: 'islands',
  'islands-3d': 'islands',
});

test('contact-reduction: four contacts carry the weight of a plate with 16 corners', async ({ page }) => {
  const { read } = await openDemo(page, 'contact-reduction');
  await expect(read('found')).toHaveText('16', { timeout: 15_000 });
  await expect(read('kept')).toHaveText('4');
  // The best four of 16 corners have 65 % of the area.
  const area = number(await read('area').textContent());
  expect(area).toBeGreaterThan(55);
  expect(area).toBeLessThanOrEqual(65);
  const weight = number(await read('real').textContent());
  await expect.poll(async () => Math.abs(number(await read('weight').textContent()) - weight), { timeout: 15_000 }).toBeLessThan(0.2);
});

test('contact-reduction-2d: four corners carry a plank with 32 contacts', async ({ page }) => {
  const { read } = await openDemo(page, 'contact-reduction', 'contact-reduction-2d');
  await expect(read('found')).toHaveText('32', { timeout: 15_000 });
  await expect(read('kept')).toHaveText('4');
  await expect(read('area')).toHaveText('100 %');
  const weight = number(await read('real').textContent());
  await expect.poll(async () => Math.abs(number(await read('weight').textContent()) - weight), { timeout: 15_000 }).toBeLessThan(0.2);
});

test('contact-reduction-pile: both towers stand, with 16 and with 4 contacts for each drum', async ({ page }) => {
  const { demo } = await openDemo(page, 'contact-reduction', 'contact-reduction-pile');
  await set(demo.getByLabel(/Bodies in each pile/), '4');
  await expect(demo.locator('.bar-value').nth(0)).toHaveText(/^6[4-8]$/, { timeout: 15_000 });
  await expect(demo.locator('.bar-value').nth(1)).toHaveText('16');
});

test('contact-clustering: a wide angle puts both slopes into one patch', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'contact-clustering');
  const patches = async () => number(await read('patches').textContent());
  // Two boxes in a corner: two faces each.
  await expect(read('contacts')).toHaveText('28', { timeout: 15_000 });
  await expect(read('patches')).toHaveText('4');
  await set(demo.getByLabel(/Normals differ/), '170');
  await expect.poll(patches).toBeLessThan(4);
});

test('contact-clustering-3d: a floor of tiles needs four contacts for each body', async ({ page }) => {
  const { demo } = await openDemo(page, 'contact-clustering', 'contact-clustering-3d');
  await expect(demo.locator('.bar-value').nth(2)).toHaveText('12', { timeout: 20_000 });
  expect(number(await demo.locator('.bar-value').nth(1).textContent())).toBeGreaterThan(20);
});

test('islands: only the tower that was hit wakes up, unless the floor connects all', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'islands');
  await demo.locator('canvas').first().hover();
  await expect(read('awake')).toHaveText('0 of 20', { timeout: 15_000 });
  await expect(read('islands')).toHaveText('4');
  await demo.getByRole('button', { name: 'Throw a ball' }).click();
  const awake = async () => number(await read('awake').textContent());
  await expect.poll(awake, { timeout: 15_000 }).toBeGreaterThanOrEqual(5);
  expect(await awake()).toBeLessThan(21);
  await demo.getByLabel(/floor connects/).check();
  await expect(read('islands')).toHaveText('1');
});
