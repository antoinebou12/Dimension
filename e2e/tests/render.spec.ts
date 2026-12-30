import { test, expect } from '@playwright/test';
import { colors, open3d } from './3d';

test('render: each scene has its own address, name and picture', async ({ page }) => {
  const { problems } = await open3d(page, '/render/');
  for (const [address, name] of [['#allshapes', 'All shapes'], ['#curves', 'Curves'], ['#aabb2d', 'Boxes around circles'], ['', 'Scene editor']]) {
    await page.evaluate((address) => (location.hash = address), address);
    await expect(page.getByRole('heading', { level: 1 })).toContainText(name);
    await expect(page.locator('#how')).not.toBeEmpty();
    await expect(page.locator('#add')).toBeVisible({ visible: address === '' });
    await expect.poll(() => colors(page), { message: name }).toBeGreaterThan(4);
  }
  // A shape in the colors of its directions has many more of them than one in its own color.
  const before = await colors(page);
  await page.getByRole('button', { name: 'Directions as colors' }).click();
  await expect.poll(() => colors(page)).toBeGreaterThan(before);
  expect(problems).toEqual([]);
});

test('render: a shape can be added, changed and removed', async ({ page }) => {
  const { problems } = await open3d(page, '/render/');
  const count = page.locator('[data-stat="count"]');
  const before = Number(await count.textContent());
  await page.getByRole('group', { name: 'Add a shape' }).getByRole('button', { name: 'Ball' }).click();
  await expect(count).toHaveText(String(before + 1));

  await page.getByText('List of all things').click();
  await page.locator('#list button').last().click();
  await expect(page.locator('#list [aria-current]')).toHaveCount(1);
  await page.getByText('Exact numbers and material').click();
  const x = page.getByLabel('Position x');
  await x.fill('1.5');
  await x.press('Enter');
  await page.getByRole('button', { name: 'Turn', exact: true }).click();
  await expect(x).toHaveValue('1.5');

  await page.getByRole('button', { name: 'Remove the selected one' }).click();
  await expect(count).toHaveText(String(before));
  await expect(page.getByRole('button', { name: 'Remove the selected one' })).toBeDisabled();
  expect(problems).toEqual([]);
});
