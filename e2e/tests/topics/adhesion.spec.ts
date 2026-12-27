import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  adhesion: 'adhesion',
  'adhesion-soft': 'adhesion',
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

test('adhesion soft: a stiff block uses more of the glue, and one side first needs less force', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'adhesion', 'adhesion-soft');
  const used = async () => {
    await expect(read('holding')).toHaveText('0 of 81', { timeout: 20_000 });
    return number(await read('used').textContent());
  };
  const soft = await used();
  await demo.getByRole('button', { name: 'Press on' }).click();
  await expect(read('holding')).toHaveText('81 of 81', { timeout: 10_000 });

  await set(demo.getByLabel(/^Stiffness/), '2.8');
  const stiff = await used();
  expect(stiff).toBeGreaterThan(soft);

  await demo.getByRole('button', { name: 'One side first' }).click();
  await drawn(page);
  expect(await used()).toBeLessThan(soft);
});
