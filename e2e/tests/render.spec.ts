import { test, expect } from '@playwright/test';
import { colors, meanColor, open3d } from './3d';

test('render: each scene has its own address, name and picture', async ({ page }) => {
  const { problems } = await open3d(page, '/render/');
  for (const [address, name] of [['#allshapes', 'All shapes'], ['#curves', 'Curves'], ['#aabb2d', 'Boxes around circles'], ['', 'Scene editor']]) {
    await page.evaluate((address) => (location.hash = address), address);
    await expect(page.getByRole('heading', { level: 1 })).toContainText(name);
    await expect(page.locator('#how')).not.toBeEmpty();
    await expect(page.locator('#add')).toBeVisible({ visible: address === '' });
    await expect.poll(() => colors(page), { message: name }).toBeGreaterThan(4);
  }
  const seen = new Set<string>();
  for (const way of ['Surfaces', 'Highlights after Phong', 'Triangles', 'Corners', 'Directions as colors']) {
    await page.getByRole('button', { name: way }).click();
    await expect.poll(async () => seen.has(String(await meanColor(page))), { message: way }).toBe(false);
    seen.add(String(await meanColor(page)));
  }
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

test('render: photos of a place light the scene', async ({ page }) => {
  const { problems } = await open3d(page, '/render/');
  const places = page.getByRole('group', { name: 'Place around the scene' });
  const sky = () => meanColor(page, 0.2);
  const seen = [await sky()];
  for (const place of ['Venice in the evening', 'Photo studio']) {
    await places.getByRole('button', { name: place }).click();
    await expect(places.getByRole('button', { name: place })).toHaveAttribute('aria-pressed', 'true');
    await expect.poll(async () => { const now = await sky(); return seen.every((old) => old.some((v, c) => Math.abs(v - now[c]) > 8)); }).toBe(true);
    seen.push(await sky());
  }

  // A red world as a Radiance file.
  const own = places.getByRole('button', { name: 'Your own 360° photo' });
  const file = (buffer: Buffer) => ({ name: 'own.hdr', mimeType: 'application/octet-stream', buffer });
  const pixels = Buffer.alloc(16 * 8 * 4, Buffer.from([200, 4, 4, 129]));
  const header = Buffer.from('#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 8 +X 16\n');
  await page.getByLabel('360° photo', { exact: true }).setInputFiles(file(Buffer.concat([header, pixels])));
  await expect(own).toHaveAttribute('aria-pressed', 'true');
  await expect.poll(async () => { const [r, g, b] = await sky(); return r > 100 && g < 60 && b < 60; }).toBe(true);

  const bright = (await sky())[0];
  await page.getByText('Exposure').click();
  await page.getByLabel('Darker or brighter').fill('-4');
  await expect.poll(async () => (await sky())[0]).toBeLessThan(bright / 2);

  // A damaged file says so, and the picture stays.
  const message = page.waitForEvent('dialog');
  void page.getByLabel('360° photo', { exact: true }).setInputFiles(file(Buffer.from('no picture')));
  const dialog = await message;
  expect(dialog.message()).toContain('cannot be shown');
  await dialog.accept();
  await expect(own).toHaveAttribute('aria-pressed', 'true');
  expect(problems).toEqual([]);
});
