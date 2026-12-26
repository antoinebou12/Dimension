import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  adhesion: 'adhesion',
  'adhesion-potential': 'adhesion',
  'adhesion-tangential': 'adhesion',
});

test('adhesion: uniform pull requires higher peak force than peeling', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'adhesion', 'adhesion');
  await expect(read('mode')).toHaveText('Peel');
  await demo.getByRole('button', { name: 'Pause' }).click();
  await set(demo.getByLabel(/^Pull height/), '1');
  await demo.getByRole('button', { name: 'Resume' }).click();
  await page.waitForTimeout(900);
  const peelPeak = number(await read('peak').textContent());

  await demo.getByRole('button', { name: 'Pull everything at once' }).click();
  await set(demo.getByLabel(/^Pull height/), '1');
  await page.waitForTimeout(900);
  const uniformPeak = number(await read('peak').textContent());
  expect(uniformPeak).toBeGreaterThan(peelPeak);
});

test('adhesion potential: equilibrium gap lies between zero and cutoff', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'adhesion', 'adhesion-potential');
  const eq = number(await read('eq').textContent());
  expect(eq).toBeGreaterThan(0);
  expect(eq).toBeLessThan(0.10);

  await set(demo.getByLabel(/^Gap/), '0.28');
  await expect(read('zone')).toHaveText('Broken');
  await expect(read('adh')).toHaveText('0 N');
});

test('adhesion tangential: adhesion breaks to zero while friction stays active', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'adhesion', 'adhesion-tangential');
  await set(demo.getByLabel(/^Distance/), '0.24');
  await expect(read('state')).toHaveText('Broken');
  await expect(read('adh')).toHaveText('0');
  expect(number(await read('fric').textContent())).toBeGreaterThan(0.3);
});
