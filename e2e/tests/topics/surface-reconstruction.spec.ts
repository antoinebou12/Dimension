import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  'surface-reconstruction': 'surface-reconstruction',
  'surface-reconstruction-plane': 'surface-reconstruction',
  'surface-reconstruction-flat': 'surface-reconstruction',
  'surface-reconstruction-holes': 'surface-reconstruction',
});

// The pictures of all steps are finished at once.
test.beforeEach(({ page }) => page.emulateMedia({ reducedMotion: 'reduce' }));

test('surface-reconstruction: a scan becomes a closed mesh, step by step', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'surface-reconstruction');
  await expect(read('open')).toHaveText('0');
  const volume = number(await read('volume').textContent());
  expect(volume).toBeGreaterThan(90);
  expect(volume).toBeLessThan(110);

  const seen = new Set([await snapshot(demo)]);
  for (let i = 0; i < 5; i++) {
    await demo.getByRole('button', { name: 'Next' }).click();
    await drawn(page);
    seen.add(await snapshot(demo));
  }
  expect(seen.size).toBe(6);

  const exact = number(await read('mean').textContent());
  await set(demo.getByLabel(/Noise/), '2');
  expect(number(await read('mean').textContent())).toBeGreaterThan(exact);
  await expect(read('open')).toHaveText('0');
});

test('surface-reconstruction: normals that point in change the flat function', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'surface-reconstruction', 'surface-reconstruction-flat');
  const level = number(await read('level').textContent());
  expect(Math.abs(level - 0.5)).toBeLessThan(0.1);
  const before = await read('inside').textContent();
  await demo.getByRole('button', { name: 'Turn 5 normals around' }).click();
  await drawn(page);
  await expect(read('wrong')).toHaveText('5');
  expect(await read('inside').textContent()).not.toBe(before);
});

test('surface-reconstruction: only Poisson closes a hole', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'surface-reconstruction', 'surface-reconstruction-holes');
  await expect(read('plane')).toContainText('Open');
  await expect(read('poisson')).toContainText('Closed');
  await set(demo.getByLabel('Shape'), 'ball');
  await set(demo.getByLabel(/Size of the hole/), '0');
  await expect(read('plane')).toContainText('Closed');
});
