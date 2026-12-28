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

test('editor loads, renders 3D canvas, and supports CRUD + physics + share link round-trip', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  const canvas = page.locator('#viewport-canvas');
  await expect(canvas).toBeVisible();

  // Verify the 3D canvas drew multiple colors (not blank).
  await expect.poll(() =>
    canvas.evaluate((el: HTMLCanvasElement) => {
      const { data } = el.getContext('2d')!.getImageData(0, 0, el.width, el.height);
      const seen = new Set<number>();
      for (let i = 0; i < data.length; i += 4 * 127) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
      return seen.size;
    }),
  ).toBeGreaterThan(8);

  // Add a box and confirm the tree count grows.
  const initialCount = Number(await page.locator('#tree-count').textContent());
  await page.getByRole('button', { name: '+ Box' }).click();
  await expect(page.locator('#tree-count')).toHaveText(String(initialCount + 1));

  // Edit name, color, and friction on the newly selected box.
  await page.locator('#obj-name').fill('Cobalt Cube');
  await page.locator('#obj-name').dispatchEvent('change');
  await page.getByRole('button', { name: 'Color #ef6b73' }).click();
  await page.getByRole('slider', { name: 'Friction (μ)' }).fill('0.88');

  // Switch solver in Physics tab.
  await page.getByRole('tab', { name: 'Physics' }).click();
  await page.locator('#sim-solver').selectOption('avbd');
  await expect(page.locator('#hud-solver')).toHaveText('avbd');

  // Switch render algorithm in Render tab.
  await page.getByRole('tab', { name: 'Render' }).click();
  for (const mode of ['wireframe', 'normals', 'shaded']) {
    await page.locator('#render-algo').selectOption(mode);
  }

  // Step simulation forward and confirm time advances.
  await page.getByRole('button', { name: 'Pause' }).click();
  const t0 = Number.parseFloat((await page.locator('#hud-time').textContent()) || '0');
  await page.getByRole('button', { name: 'Step' }).click();
  const t1 = Number.parseFloat((await page.locator('#hud-time').textContent()) || '0');
  expect(t1).toBeGreaterThan(t0);

  // Click Share link -> URL gets ?scene=... -> reload preserves edits!
  await page.getByRole('button', { name: 'Share link' }).click();
  await expect(page).toHaveURL(/\?scene=/);
  const sharedUrl = page.url();

  await page.goto('about:blank');
  await page.goto(sharedUrl);
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  await expect(page.locator('#hud-solver')).toHaveText('avbd');
  await expect(page.locator('#scene-tree')).toContainText('Cobalt Cube');
});

test('editor imports sample URDF and sample USDA without errors', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });

  await page.getByRole('button', { name: 'Import' }).click();
  await page.getByRole('button', { name: 'Load sample URDF' }).click();
  await page.getByRole('button', { name: 'Import into scene' }).click();
  await expect(page.locator('#scene-tree')).toContainText('Robot: atelier_arm');

  await page.getByRole('button', { name: 'Import' }).click();
  await page.getByRole('button', { name: 'Load sample USDA' }).click();
  await page.getByRole('button', { name: 'Import into scene' }).click();
  await expect(page.locator('#scene-tree')).toContainText('USD Stage');
  await expect(page.locator('#scene-tree')).toContainText('BlockA');
});

test('editor fits on a 375px phone without horizontal overflow', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});

test('editor supports 2D mode, water/springs/rods/thin, cut tool, and graph lab', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });

  await page.locator('#preset-select').selectOption('water-and-thin');
  await expect(page.locator('#hud-particles')).not.toHaveText('0');

  await page.locator('#preset-select').selectOption('springs-and-rods');
  await expect(page.locator('#hud-mode')).toHaveText('2D');
  const stage = (await page.locator('#viewport-canvas').boundingBox())!;
  await page.mouse.move(stage.x + stage.width * 0.15, stage.y + stage.height * 0.4);
  await page.mouse.down();
  await page.mouse.move(stage.x + stage.width * 0.85, stage.y + stage.height * 0.4, { steps: 6 });
  await page.mouse.up();
  await expect(page.locator('#editor-comment-text')).toContainText('Cut!');

  await page.locator('#preset-select').selectOption('graph-lab');
  await expect(page.locator('#pane-graph')).toBeVisible();
  await page.locator('#graph-algo').selectOption('prim');
  await expect(page.locator('#pane-graph')).toContainText('Prim MST');
});
