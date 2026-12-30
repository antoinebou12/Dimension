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
  numerical: ['roots', 'quadrature', 'diff', 'ode', 'interpolation'],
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

test('linear step-by-step walkthroughs advance cleanly', async ({ page }) => {
  for (const [sec, id] of [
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

/** All numbers in a text, with − and thousands separators. */
const numbers = (s: string) => [...s.replace(/−/g, '-').replace(/(\d),(?=\d{3})/g, '$1').matchAll(/-?\d+(\.\d+)?/g)].map((m) => Number(m[0]));

/** A measurement starts when its section comes into view, even if its chart is further down. */
async function measured(page: Page, id: string, result: string) {
  await expect(text(page, id)).toContainText(result, { timeout: 25_000 });
}

test('storage: the picture counts cache lines, and the times come from this computer', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-storage');
  const lab = page.locator('#storage-lab');
  const step = lab.getByRole('slider').first();
  await step.fill('64');
  await expect(lab).toContainText('64 numbers read, 8 lines fetched');
  await lab.getByRole('button', { name: 'along the rows' }).click();
  await step.fill('64');
  await expect(lab).toContainText('64 numbers read, 64 lines fetched');
  await measured(page, 'storage-result', 'times as long');
});

test('matrix: a number of the product is explained, and the loop orders are timed', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-matrix');
  await page.locator('#matrix-product').getByRole('slider').fill('6');
  await expect(text(page, 'out-matrix')).toHaveText('0 · 3 + 4 · 5 + 1 · 20 = 40');
  await measured(page, 'loops-result', 'in blocks');
});

test('large matrices: 64-bit and 32-bit numbers are timed', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-matrix-large');
  await page.locator('#large-matrix-run').click();
  await expect(text(page, 'out-large-matrix')).toContainText('f32', { timeout: 25_000 });
  await expect(page.locator('#large-matrix-run')).toBeEnabled();
});

test('sparse: three formats hold the same matrix, and dense wins when it is full', async ({ page }) => {
  // The long page with all sections: the one in view measures before the others.
  await page.goto('/mathlib/linear/');
  await page.locator('#sec-sparse').scrollIntoViewIfNeeded();
  const arrays = page.locator('#sparse-arrays');
  for (const [format, name] of [['COO', 'column'], ['CSC', 'column start'], ['CSR', 'row start']] as const) {
    await page.locator('#sparse-lab').getByRole('button', { name: format, exact: true }).click();
    await expect(arrays).toContainText(name);
  }
  await expect(page.locator('#sparse-bytes')).toContainText('763 MiB');
  await measured(page, 'out-sparse-bench', '%');
});

test('precision: f32 takes half the memory, and Kahan summation saves the clock', async ({ page }) => {
  await page.goto('/mathlib/linear/#sec-precision');
  await expect(page.locator('#precision-bytes')).toContainText('61 MiB');
  await page.getByRole('button', { name: 'a long sum' }).click();
  await expect(text(page, 'out-precision-err')).toContainText(/wrong by 14\.4 hours, with Kahan summation by 0\.\d+ s/);
  await measured(page, 'out-precision-bench', 'With SIMD');
});

test('roots: Newton doubles the digits, and a wrong formula is explained', async ({ page }) => {
  await page.goto('/mathlib/numerical/#sec-roots');
  await expect(page.locator('#roots-table')).toContainText('Brent');
  await page.getByRole('button', { name: 'Your own formula' }).click();
  const formula = page.getByLabel('f(x) =').first();
  await formula.fill('x^2 - 2');
  await expect(page.locator('#roots-table')).toContainText('Newton');
  await formula.fill('x^2 -');
  await expect(page.locator('#sec-roots .problem')).not.toBeEmpty();
});

test('integration, derivative and interpolation give the known answers', async ({ page }) => {
  await page.goto('/mathlib/numerical/#sec-quadrature');
  await page.getByRole('button', { name: 'Adaptive' }).click();
  await expect(text(page, 'out-quad')).toContainText('The right answer is');
  const [, value, right] = numbers((await text(page, 'out-quad').textContent())!);
  expect(Math.abs(value - right)).toBeLessThan(0.02);

  await page.goto('/mathlib/numerical/#sec-diff');
  await expect(text(page, 'out-diff-step')).toContainText('0.5403023');

  await page.goto('/mathlib/numerical/#sec-interpolation');
  await page.getByRole('button', { name: 'a smooth hill' }).click();
  await expect(text(page, 'out-interpolation')).toContainText('Largest distance');
});

test('differential equations: every problem is solved by every method', async ({ page }) => {
  await page.goto('/mathlib/numerical/#sec-ode');
  for (const problem of ['Hot coffee', 'Hares and lynxes', 'Pendulum', 'Epidemic', 'Your own formula']) {
    await page.locator('#ode-lab').getByRole('button', { name: problem }).click();
    await expect(text(page, 'out-ode')).toContainText('At the end:');
  }
});
