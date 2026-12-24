import { test, expect } from '@playwright/test';
import { colors, open3d } from './3d';

test('geometry: the meshes are drawn', async ({ page }) => {
  const { problems } = await open3d(page, '/geometry/');
  await expect.poll(() => colors(page)).toBeGreaterThan(8);
  expect(problems).toEqual([]);
});
