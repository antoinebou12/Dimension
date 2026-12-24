import { test, expect } from '@playwright/test';
import { colors, open3d } from './3d';

test('physics: things drop, and every solver runs', async ({ page }) => {
  const { problems } = await open3d(page, '/physics/');
  const count = page.locator('#body-count');
  await expect(count).toHaveText('4');
  expect(await colors(page)).toBeGreaterThan(8);

  const press = (name: string) => page.getByRole('button', { name, exact: true }).click();
  await press('Box');
  await press('Jelly');
  await press('Water');
  await expect(count).toHaveText('7');
  for (const [group, names] of [['Solver for solid things', ['XPBD', 'AVBD', 'Soft step']], ['Solver for jelly', ['XPBD', 'NeDO', 'VBD']]] as const) {
    for (const name of names) {
      const button = page.getByRole('group', { name: group }).getByRole('button', { name });
      await button.click();
      await expect(button).toHaveAttribute('aria-pressed', 'true');
    }
  }
  await press('Start again');
  await expect(count).toHaveText('4');
  expect(problems).toEqual([]);
});
