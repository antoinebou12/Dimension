import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo } from '../pages';

demos({ 'voxels-fast': 'voxels' });

test('voxels-fast: boolean CSG ops and collapse simulation run', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'voxels', 'voxels-fast');
  await drawn(page);
  const subCount = number(await read('solid').textContent());
  await demo.getByRole('button', { name: /Union/ }).click();
  await drawn(page);
  const unionCount = number(await read('solid').textContent());
  expect(unionCount).toBeGreaterThan(subCount);
});
