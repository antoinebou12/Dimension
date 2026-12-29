import { test, expect, type Page } from '@playwright/test';

// The math demos. They run the real library, so the tests check its numbers.

const problems: string[] = [];
test.beforeEach(({ page }) => {
  problems.length = 0;
  page.on('pageerror', (e) => problems.push(e.message));
});
test.afterEach(() => expect(problems).toEqual([]));

const text = (page: Page, id: string) => page.locator(`#${id}`);

/** Pages with several demos, and the names of their sections. */
const SECTIONS = {
  graph: ['graph', 'grid-pathfinding', 'graph-coloring', 'graph-tree'],
  ml: ['pca', 'svm', 'dbscan'],
  optimization: ['simplex', 'linesearch', 'pso', 'lm', 'lbfgsb'],
  linear: [
    'vector', 'storage', 'matrix', 'matrix-large', 'vector-cpu-gpu', 'basic-f32', 'matrix-vector',
    'solve', 'lu', 'cholesky', 'qr', 'svd', 'damped', 'sparse', 'precision',
  ],
  numerical: ['roots', 'quadrature', 'diff', 'ode'],
} as const;

for (const [path, sections] of Object.entries(SECTIONS)) {
  test(`${path}: an address shows one demo, without it all of them`, async ({ page }) => {
    await page.goto(`/mathlib/${path}/`);
    await expect(page.locator('section.section:visible')).toHaveCount(sections.length);
    for (const section of sections) {
      await page.goto(`/mathlib/${path}/#sec-${section}`);
      await expect(page.locator('section.section:visible')).toHaveCount(1);
      await expect(page.locator(`#sec-${section}`)).toBeVisible();
      const name = (await page.locator(`#sec-${section} h2`).textContent())!;
      expect(name.trim().length).toBeGreaterThan(2);
      await expect(page.locator('h1')).toBeInViewport();
    }
    await expect(page.locator('#error-callout')).toBeHidden();
  });
}

test('the links below a demo lead through the page', async ({ page }) => {
  await page.goto('/mathlib/ml/#sec-dbscan');
  const more = page.getByRole('navigation', { name: 'More algorithms' });
  await more.getByRole('link', { name: 'Next PCA' }).click();
  await expect(page.locator('#sec-pca')).toBeVisible();
  await expect(page.getByRole('heading', { level: 1 })).toContainText('PCA');
  await page.goBack();
  await expect(page.locator('#sec-dbscan')).toBeVisible();
});

for (const path of ['gpu', 'distance', 'noise', 'transforms', 'camera', 'viz', 'monte_carlo', 'recommendation']) {
  test(`${path}: loads without a problem`, async ({ page }) => {
    await page.goto(`/mathlib/${path}/`, { waitUntil: 'networkidle' });
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(page.locator('#error-callout')).toBeHidden();
  });
}

test('the old list of the math demos still works', async ({ page }) => {
  await page.goto('/mathlib/');
  await expect(page.getByRole('heading', { name: /mathlib WASM/i })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Linear algebra' })).toBeVisible();
});

test('DBSCAN separates the two arcs and leaves out the noise', async ({ page }) => {
  await page.goto('/mathlib/ml/#sec-dbscan');
  for (const example of ['Two arcs', 'Two groups']) {
    await page.getByRole('button', { name: example }).click();
    await expect(text(page, 'out-dbscan')).toContainText('n_clusters: 2');
    await expect(text(page, 'out-dbscan')).toContainText(/noise, noise, noise\]/);
  }
});

test('SVM puts every point on its side', async ({ page }) => {
  await page.goto('/mathlib/ml/#sec-svm');
  for (const kernel of ['Linear', 'RBF']) {
    await page.getByRole('button', { name: kernel }).click();
    for (const example of ['Example 1', 'Example 2']) {
      await page.locator('#svm-examples').getByRole('button', { name: example }).click();
      const sides = (await text(page, 'out-svm').textContent())!.match(/Predictions: \[([^\]]*)\]/)![1].split(', ').map(Number);
      const change = sides.indexOf(-1);
      expect(change, `${kernel}, ${example}`).toBeGreaterThan(10);
      expect(sides, `${kernel}, ${example}`).toEqual(sides.map((_, i) => (i < change ? 1 : -1)));
    }
  }
});

test('SVD gives the exact singular values', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-svd');
  // sqrt(2 + sqrt 2) and sqrt(2 - sqrt 2)
  await expect(text(page, 'out-svd')).toContainText('1.8478, 0.7654');
});

test('the solvers find x', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-solve');
  await expect(text(page, 'out-solve')).toContainText('[1, 1]');
});

test('the speed test measures 64-bit and 32-bit numbers', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-matrix-large');
  await page.getByLabel('Size').selectOption('64');
  await page.locator('#large-matrix-run').click();
  await expect(text(page, 'out-large-matrix')).toContainText('Sample C[0,0]', { timeout: 30_000 });
  await expect(text(page, 'out-large-matrix')).toContainText('CPU (f64)');
  await expect(text(page, 'out-large-matrix')).toContainText('CPU (f32)');
});

test('linear step-by-step walkthroughs advance cleanly', async ({ page }) => {
  for (const [sec, id] of [
    ['matrix', 'matmul'],
    ['matrix-vector', 'matvec'],
    ['lu', 'lu'],
    ['cholesky', 'cholesky'],
    ['qr', 'qr'],
    ['svd', 'svd'],
  ] as const) {
    await page.goto(`/mathlib/linear/#sec-${sec}`);
    const card = page.locator(`[data-stepper="${id}"]`);
    await expect(card).toBeVisible();
    await expect(card.locator('.stepper-count')).toContainText('Step 1 /');
    await card.getByRole('button', { name: 'Next' }).click();
    await expect(card.locator('.stepper-count')).toContainText('Step 2 /');
  }
});

test('transforms page runs FFT, DCT-II, multi-level Haar, and db4 reconstruction', async ({ page }) => {
  await page.goto('/mathlib/transforms/', { waitUntil: 'networkidle' });
  await expect(text(page, 'out-transforms')).toContainText('FFT-64');
  for (const [label, expected] of [
    ['DCT-II', 'DCT-II'],
    ['Haar (Multi-level)', 'Haar (3 levels)'],
    ['Daubechies-4 (db4)', 'Daubechies-4'],
  ] as const) {
    await page.getByRole('button', { name: label, exact: true }).click();
    await expect(text(page, 'out-transforms')).toContainText(expected);
    await expect(text(page, 'out-transforms')).toContainText('SNR');
  }
});

test('camera 3D renders live viewport, frustum planes, and depth precision', async ({ page }) => {
  await page.goto('/mathlib/camera/', { waitUntil: 'networkidle' });
  await expect(text(page, 'camera-depth-info')).toContainText('far/near');
  await expect(page.locator('#canvas-camera-3d')).toBeVisible();
  await expect(page.locator('#canvas-frustum')).toBeVisible();
  await page.getByRole('button', { name: 'Near clip test' }).click();
  await expect(text(page, 'out-camera')).toContainText('near 3.80');
});

test('gpu page shows CPU vs GPU verification and switches examples cleanly', async ({ page }) => {
  await page.goto('/mathlib/gpu/', { waitUntil: 'networkidle' });
  await expect(text(page, 'gpu-status')).toContainText(/WebGPU ready|WebGPU unavailable|no GPU support/);
  await expect(text(page, 'out-gpu')).toContainText('A×B');
  for (const name of ['Matrix × vector', 'Dot product', 'Vector add']) {
    await page.locator('#gpu-examples').getByRole('button', { name, exact: true }).click();
    await expect(text(page, 'out-gpu')).toContainText(/CPU|GPU/);
  }
});

test('sparse interactive grid switches CSR/CSC/COO and steps SpMV', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-sparse', { waitUntil: 'networkidle' });
  const host = page.locator('#sparse-interactive');
  await expect(host).toContainText('row_ptr');
  await host.getByRole('button', { name: 'CSC' }).click();
  await expect(host).toContainText('col_ptr');
  await host.getByRole('button', { name: 'COO' }).click();
  await expect(host).toContainText('rows');
  await host.getByRole('button', { name: 'CSR' }).click();
  await host.getByRole('button', { name: 'Next' }).click();
  await expect(host).toContainText('SpMV row 1:');
  await expect(text(page, 'out-sparse-bench')).toContainText('CSR');
});

test('storage benchmark and f32 vs f64 precision lab run cleanly', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-storage', { waitUntil: 'networkidle' });
  await expect(page.locator('#storage-bench-host')).toContainText('Stride-1:');

  await page.goto('/mathlib/linear/#sec-precision', { waitUntil: 'networkidle' });
  await expect(text(page, 'out-precision-bench')).toContainText('2.0x smaller');
  await expect(text(page, 'out-precision-err')).toContainText('Kahan f32');
  await page.getByRole('button', { name: 'Catastrophic cancellation' }).click();
  await expect(text(page, 'out-precision-err')).toContainText('naive f32');
});

test('numerical real-world examples and V-curve render cleanly', async ({ page }) => {
  await page.goto('/mathlib/numerical/', { waitUntil: 'networkidle' });
  await expect(page.locator('#roots-table')).toContainText('brent');
  await expect(page.locator('#quad-table')).toContainText('simpson');
  await expect(text(page, 'out-diff')).toContainText('4th-ord');
  await expect(text(page, 'out-ode')).toContainText('BDF2=');
});
