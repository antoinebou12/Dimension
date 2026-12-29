import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo } from '../pages';

demos({ 'multigrid-grid': 'multigrid' });

test('multigrid: matches brute force exactly across presets', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'multigrid', 'multigrid-grid');
  await drawn(page);
  await expect(read('exact')).toHaveText('Yes (100%)');
  expect(number(await read('brute').textContent())).toBeGreaterThan(500);
  await demo.getByRole('button', { name: 'Clusters' }).click();
  await drawn(page);
  await expect(read('exact')).toHaveText('Yes (100%)');
});
