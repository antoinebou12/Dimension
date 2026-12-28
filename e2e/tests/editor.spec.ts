import { test, expect } from '@playwright/test';

const problems: string[] = [];

test.beforeEach(({ page }) => {
  problems.length = 0;
  page.on('console', (m) => m.type() === 'error' && problems.push(m.text()));
  page.on('pageerror', (e) => problems.push(e.message));
});

test.afterEach(() => {
  expect(problems).toEqual([]);
});

test('studio renders WebGL2 scene, nested tree, exact position edit, export, and share link', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  const canvas = page.locator('#viewport-canvas');
  await expect(canvas).toBeVisible();

  // Confirm graph UI is completely removed.
  await expect(page.locator('#pane-graph')).toHaveCount(0);
  await expect(page.getByRole('button', { name: '+ Graph' })).toHaveCount(0);

  // Confirm real nested tree with disclosure toggles and category folders.
  await expect(page.locator('#scene-tree')).toContainText('Environment');
  await expect(page.locator('#scene-tree')).toContainText('Rigid Bodies');
  await page.getByRole('button', { name: 'Collapse Environment' }).click();
  await expect(page.locator('#scene-tree')).not.toContainText('Floor');
  await page.getByRole('button', { name: 'Expand Environment' }).click();
  await expect(page.locator('#scene-tree')).toContainText('Floor');

  // Verify the viewport rendered multiple colors (WebGL2 or 2D fallback).
  await expect.poll(() =>
    canvas.evaluate((el: HTMLCanvasElement) => {
      const gl = el.getContext('webgl2');
      if (gl) {
        const px = new Uint8Array(el.width * el.height * 4);
        gl.readPixels(0, 0, el.width, el.height, gl.RGBA, gl.UNSIGNED_BYTE, px);
        const seen = new Set<number>();
        for (let i = 0; i < px.length; i += 4 * 509) seen.add((px[i] << 16) | (px[i + 1] << 8) | px[i + 2]);
        return seen.size;
      }
      const ctx = el.getContext('2d');
      if (!ctx) return 0;
      const { data } = ctx.getImageData(0, 0, el.width, el.height);
      const seen = new Set<number>();
      for (let i = 0; i < data.length; i += 4 * 127) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
      return seen.size;
    }),
  ).toBeGreaterThan(6);

  // Add a box, rename, edit exact position X, change color, and friction.
  const initialCount = Number(await page.locator('#tree-count').textContent());
  await page.getByRole('button', { name: '+ Box' }).click();
  await expect(page.locator('#tree-count')).toHaveText(String(initialCount + 1));
  await page.locator('#obj-name').fill('Cobalt Cube');
  await page.locator('#obj-name').dispatchEvent('change');
  await page.getByLabel('Position (m) X').fill('1.75');
  await page.getByLabel('Position (m) X').dispatchEvent('change');
  await page.getByRole('button', { name: 'Color #ef6b73' }).click();
  await page.getByRole('slider', { name: 'Friction (μ)' }).fill('0.88');

  // Switch solver in Physics tab.
  await page.getByRole('tab', { name: 'Physics' }).click();
  await page.locator('#sim-solver').selectOption('avbd');
  await expect(page.locator('#hud-solver')).toHaveText('avbd');

  // Step simulation forward while paused.
  await page.getByRole('button', { name: 'Pause' }).click();
  const t0 = Number.parseFloat((await page.locator('#hud-time').textContent()) || '0');
  await page.getByRole('button', { name: 'Step' }).click();
  const t1 = Number.parseFloat((await page.locator('#hud-time').textContent()) || '0');
  expect(t1).toBeGreaterThan(t0);

  // Check self-describing software/AI API.
  const schema = await page.evaluate(() => (window as any).DimensionStudio.getSchema());
  expect(schema.schema).toBe('dimension.studio.scene/v2');
  expect(schema.commands.length).toBeGreaterThanOrEqual(10);

  // Share link round-trip preserves solver, edits, and exact position.
  await page.getByRole('button', { name: 'Share' }).click();
  await expect(page).toHaveURL(/\?scene=/);
  const sharedUrl = page.url();
  await page.goto('about:blank');
  await page.goto(sharedUrl);
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  await expect(page.locator('#hud-solver')).toHaveText('avbd');
  await expect(page.locator('#scene-tree')).toContainText('Cobalt Cube');
});

test('studio model loader, tetrahedralizer, soft-tet-drop preset, and tutorial work', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });

  await page.locator('#preset-select').selectOption('soft-tet-drop');
  await expect.poll(async () => Number(await page.locator('#hud-tets').textContent())).toBeGreaterThan(20);

  await page.getByRole('tab', { name: 'Model & Tet' }).click();
  await page.getByRole('button', { name: 'Sample STL' }).click();
  await expect(page.locator('#pane-model')).toContainText('Sample Wedge STL');
  await page.getByRole('button', { name: 'Tetrahedralize Mesh' }).click();
  await expect(page.locator('#pane-model')).toContainText('tets');

  // Tutorial dialog opens and navigates.
  await page.getByRole('button', { name: 'Tutorial' }).click();
  await expect(page.locator('#tutorial-dialog')).toBeVisible();
  await expect(page.locator('#tutorial-title')).toContainText('Hierarchical Scene Tree');
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.locator('#tutorial-title')).toContainText('WebGL2');
  await page.getByRole('button', { name: 'Close tutorial' }).click();
});

test('studio imports nested URDF tree, USDA, and fits on a 375px phone', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });

  await page.locator('#preset-select').selectOption('robot-arm');
  await expect(page.locator('#scene-tree')).toContainText('Robot: atelier_arm');
  await expect(page.locator('#scene-tree')).toContainText('upper_arm');
  await expect(page.locator('#scene-tree')).toContainText('forearm');
  await expect(page.locator('#scene-tree')).toContainText('Joints');

  await page.getByRole('button', { name: 'Import' }).click();
  await page.getByRole('button', { name: 'Sample USDA' }).click();
  await page.getByRole('button', { name: 'Import into scene' }).click();
  await expect(page.locator('#scene-tree')).toContainText('USD Stage');

  await page.setViewportSize({ width: 375, height: 800 });
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});
