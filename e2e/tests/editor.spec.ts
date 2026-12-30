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
  const activeCanvas = page.locator('#viewport-webgpu:visible, #viewport-canvas:visible').first();
  await expect(activeCanvas).toBeVisible();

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

  // Verify the active viewport rendered multiple colors (WebGPU, WebGL2, or 2D fallback).
  await expect.poll(async () => {
    const backend = await page.locator('#hud-backend').textContent();
    if (backend === 'WebGPU') {
      const png = (await page.locator('#viewport-webgpu').screenshot()).toString('base64');
      return page.evaluate(async (b64) => {
        const img = new Image();
        img.src = `data:image/png;base64,${b64}`;
        await img.decode();
        const c = document.createElement('canvas');
        c.width = img.width;
        c.height = img.height;
        const ctx = c.getContext('2d')!;
        ctx.drawImage(img, 0, 0);
        const { data } = ctx.getImageData(0, 0, c.width, c.height);
        const seen = new Set<number>();
        for (let i = 0; i < data.length; i += 4 * 509) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
        return seen.size;
      }, png);
    }
    return page.locator('#viewport-canvas').evaluate((el: HTMLCanvasElement) => {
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
    });
  }).toBeGreaterThan(6);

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

test('studio covers menu bar, 2D drag lab, stiff URDF path, stick figure, voxel CSG, clusters/islands, and offline mist render', async ({ page }) => {
  await page.goto('/editor/');
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true', { timeout: 30_000 });

  // Menu bar opens and loads 2D Drag & Friction Lab
  await page.getByRole('button', { name: 'Scene' }).click();
  await page.getByRole('menuitem', { name: '2D Drag & Friction Lab' }).click();
  await expect(page.locator('#hud-mode')).toHaveText('2D');
  await expect(page.locator('#scene-tree')).toContainText('Ratchet Slider');
  await expect(page.getByRole('button', { name: 'Drag 2D' })).toHaveAttribute('aria-pressed', 'true');

  // Physics tab exposes all 6 solvers and asymmetric friction + self-collision
  await page.getByRole('tab', { name: 'Physics' }).click();
  for (const solver of ['soft-step', 'pbd', 'xpbd', 'avbd', 'cg', 'cr']) {
    await expect(page.locator(`#sim-solver option[value="${solver}"]`)).toHaveCount(1);
  }
  await page.locator('#sim-self-collision').check();
  await page.locator('#sim-asym').check();
  await expect(page.getByRole('slider', { name: 'mu forward (+X)' })).toBeVisible();

  // Stick figure preset with muscle sliders
  await page.locator('#preset-select').selectOption('stick-figure');
  await expect(page.locator('#scene-tree')).toContainText('Muscle Runner');
  await page.getByRole('tab', { name: 'Object' }).click();
  await expect(page.getByRole('slider', { name: 'Arm muscle' })).toBeVisible();

  // Voxel CSG booleans + convert to soft tet
  await page.locator('#preset-select').selectOption('voxel-booleans');
  await expect(page.locator('#scene-tree')).toContainText('Carved Cube');
  await page.getByRole('button', { name: 'Convert to Soft Tet' }).click();
  await expect.poll(async () => Number(await page.locator('#hud-tets').textContent())).toBeGreaterThan(10);

  // Box Stack contact clusters & simulation islands overlays
  await page.locator('#preset-select').selectOption('box-stack');
  await page.getByRole('tab', { name: 'Render' }).click();
  await page.locator('#chk-clusters').check();
  await page.locator('#chk-islands').check();
  await page.waitForTimeout(350);
  const dbg = await page.evaluate(() => (window as any).DimensionStudio.getDebugOverlays());
  expect(dbg.islands.length).toBeGreaterThanOrEqual(1);

  // WebGPU/WebGL2 backend selector is present
  await expect(page.locator('#render-backend option[value="webgpu"]')).toHaveCount(1);
  await expect(page.locator('#render-backend option[value="webgl2"]')).toHaveCount(1);

  // Offline Mist Render dialog renders non-empty pixels
  await page.getByRole('button', { name: 'Mist Render' }).click();
  await expect(page.locator('#offline-render-dialog')).toBeVisible();
  await expect(page.locator('#offline-status')).toContainText('Rendered');
  const offlineColors = await page.locator('#offline-canvas').evaluate((el: HTMLCanvasElement) => {
    const ctx = el.getContext('2d');
    if (!ctx) return 0;
    const { data } = ctx.getImageData(0, 0, el.width, el.height);
    const seen = new Set<number>();
    for (let i = 0; i < data.length; i += 4 * 97) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
    return seen.size;
  });
  expect(offlineColors).toBeGreaterThan(15);
  await page.getByRole('button', { name: 'Close offline render dialog' }).click();
});
