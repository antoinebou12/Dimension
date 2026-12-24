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
  ml: ['kmeans', 'pca', 'svm', 'dbscan'],
  optimization: ['simplex', 'linesearch', 'pso', 'lm', 'lbfgsb'],
  linear: [
    'vector', 'storage', 'matrix', 'matrix-large', 'vector-cpu-gpu', 'basic-f32', 'matrix-vector',
    'solve', 'lu', 'cholesky', 'qr', 'svd', 'damped', 'sparse',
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
  await page.goto('/mathlib/ml/#sec-kmeans');
  const more = page.getByRole('navigation', { name: 'More algorithms' });
  await more.getByRole('link', { name: 'Next DBSCAN' }).click();
  await expect(page.locator('#sec-dbscan')).toBeVisible();
  await expect(page.getByRole('heading', { level: 1 })).toContainText('DBSCAN');
  await page.goBack();
  await expect(page.locator('#sec-kmeans')).toBeVisible();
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

test('K-means finds the groups that the points were made of', async ({ page }) => {
  await page.goto('/mathlib/ml/#sec-kmeans');
  for (const [example, groups] of [['3 groups', 3], ['2 groups', 2], ['3 groups in 3D', 3]] as const) {
    await page.getByRole('button', { name: example, exact: true }).click();
    const labels = (await text(page, 'out-kmeans').textContent())!.match(/Labels: \[([^\]]*)\]/)![1].split(', ');
    // The points of the groups take turns.
    expect(labels).toEqual(labels.map((_, i) => String(i % groups)));
  }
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
