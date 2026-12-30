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
  transforms: ['fft', 'dct', 'wavelet'],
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

for (const path of ['gpu', 'distance', 'noise', 'camera', 'viz', 'monte_carlo', 'recommendation']) {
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

/** A demo about matrices: its numbers, its sentence, and the cells of its grids. */
async function matrixDemo(page: Page, section: string, name = section) {
  await page.goto(`/mathlib/linear/#sec-${section}`);
  const demo = page.locator(`[data-demo="${name}"]`);
  await demo.scrollIntoViewIfNeeded();
  await expect(demo).toHaveAttribute('data-state', 'ready');
  return {
    demo,
    value: (key: string) => demo.locator(`[data-value="${key}"]`),
    caption: demo.locator('.caption').first(),
    cell: (label: string) => demo.getByLabel(label, { exact: true }),
    pick: (label: string) => demo.getByRole('button', { name: label, exact: true }).click(),
    /** Goes to a step, counted from the end if it is negative. */
    async step(n: number) {
      const slider = demo.locator('.player input');
      const max = Number(await slider.getAttribute('max'));
      await slider.fill(String(n < 0 ? max + 1 + n : n));
    },
  };
}

test('vectors add, multiply and measure', async ({ page }) => {
  const { value, caption, cell, pick, step } = await matrixDemo(page, 'vector');
  await expect(value('sum')).toHaveText('(6, 4)');
  await expect(value('dot')).toHaveText('11');
  await pick('Dot product');
  await pick('Right angle');
  await expect(value('dot')).toHaveText('0');
  await expect(value('angle')).toHaveText('90°');
  await cell('b row 1 column 1').fill('-4');
  await expect(value('dot')).toHaveText('−5');
  await step(-1);
  await expect(caption).toContainText('shadow of length −1');
  await pick('3D');
  await pick('1, 2, 2, 3');
  await expect(value('a')).toHaveText('3');
  await pick('Length');
  await step(-1);
  await expect(caption).toContainText('√9 = 3');
});

const distanceDemo = async (page: Page, name: string) => {
  await page.goto('/mathlib/distance/');
  const demo = page.locator(`[data-demo="${name}"]`);
  await demo.scrollIntoViewIfNeeded();
  await expect(demo).toHaveAttribute('data-state', 'ready');
  return {
    demo,
    value: (key: string) => demo.locator(`[data-value="${key}"]`),
    caption: demo.locator('.caption'),
    pick: (label: string) => demo.getByRole('button', { name: label, exact: true }).click(),
  };
};

test('distance: one number leads from the streets to the chess king', async ({ page }) => {
  const { demo, value, caption, pick } = await distanceDemo(page, 'ways');
  await expect(value('now')).toHaveText('6');
  await demo.getByRole('slider', { name: 'Exponent p' }).fill('0.5');
  await expect(value('now')).toHaveText('4.47');
  await pick('Chess king');
  await expect(caption).toContainText('form a square');
  await expect(value('now')).toHaveText('4');
  await pick('3D');
  await expect(value('streets')).toHaveText('6');
  await expect(value('now')).toHaveText('3');
  await expect(caption).toContainText('form a cube');
});

test('distance: the angle does not care how long an arrow is', async ({ page }) => {
  const { demo, value, pick } = await distanceDemo(page, 'angle');
  await expect(value('similarity')).toHaveText('0.71');
  const before = await value('straight').textContent();
  await demo.getByRole('slider', { name: 'Length of a' }).fill('5');
  await expect(value('similarity')).toHaveText('0.71');
  await expect(value('straight')).not.toHaveText(before!);
  await pick('3D');
  await pick('Opposite');
  await expect(value('angular')).toHaveText('2.00');
});

test('distance: each way to measure has another nearest point', async ({ page }) => {
  const { demo, caption, pick } = await distanceDemo(page, 'nearest');
  const winner = (row: string) => demo.locator(`[data-row="${row}"] .winner`);
  for (const [row, far] of Object.entries({ streets: '3.20', straight: '2.95', king: '2.30', angle: '0.00' })) await expect(winner(row)).toHaveText(far);
  await pick('Along streets');
  await expect(caption).toContainText('nearest to A');
  await pick('3D');
  await pick('Angle');
  await expect(caption).toContainText('D lies most in your direction');
});

test('matrix times vector mixes the columns', async ({ page }) => {
  const { demo, value, caption, cell, pick, step } = await matrixDemo(page, 'matrix-vector');
  await pick('Shear');
  await step(3);
  await expect(caption).toContainText('y = (3, 2)');
  await expect(value('det')).toHaveText('1');
  await pick('Mirror');
  await expect(value('side')).toHaveText('turned over');
  await pick('Flatten');
  await expect(value('det')).toHaveText('0');
  await cell('A row 2 column 2').fill('3');
  await expect(value('area')).toHaveText('5');
  await expect(demo.locator('.example-selector .active')).toHaveCount(0);
});

test('elimination finds one answer, none, or many', async ({ page }) => {
  const { demo, value, caption, cell, pick, step } = await matrixDemo(page, 'solve');
  await expect(value('x')).toHaveText('(2, 1)');
  await pick('No answer');
  await expect(value('x')).toHaveText('none');
  await step(-1);
  await expect(caption).toContainText('never true');
  await pick('Many answers');
  await expect(value('x')).toHaveText('many');
  await expect(value('condition')).toHaveText('∞');
  await pick('Nearly parallel');
  const wide = demo.getByLabel(/Each number of b/);
  await wide.fill('0.1');
  await expect(value('off')).toHaveText('1.49');
  await pick('3 unknowns');
  await expect(value('x')).toHaveText('(2, 1, −1)');
  await cell('Your equations row 1 column 4').fill('8');
  await expect(value('x')).not.toHaveText('(2, 1, −1)');
});

test('LU stores the factors where the zeros appear', async ({ page }) => {
  const { demo, value, caption, cell, pick, step } = await matrixDemo(page, 'lu');
  await expect(value('det')).toHaveText('−20');
  await step(1);
  await expect(caption).toContainText('rows 1 and 2 change places');
  await step(2);
  await expect(caption).toContainText('2 / 4 = 0.5');
  await expect(demo.locator('td.stored').first()).toHaveText('0.5');
  await step(-1);
  await expect(value('x')).toHaveText('(1, 2, −1)');
  await pick('2 × 2');
  await cell('A row 2 column 1').fill('8');
  await step(-1);
  await expect(value('det')).toHaveText('−23');
  await pick('Flat box');
  await step(-1);
  await expect(caption).toContainText('flat');
});

test('a tiny pivot spoils f32, and L and U pay off', async ({ page }) => {
  const pivot = await matrixDemo(page, 'lu', 'lu-pivot');
  await expect(pivot.demo).toContainText('x, wrong');
  await expect(pivot.demo).toContainText('x, right');
  await pivot.pick('f64, 16 digits');
  await expect(pivot.demo).not.toContainText('x, wrong');
  const work = await matrixDemo(page, 'lu', 'lu-work');
  await expect(work.value('solve')).toHaveText('40 thousand');
  await expect(work.value('factor')).toHaveText('2.67 million');
  await work.pick('Measure on this computer');
  await expect(work.demo.locator('p[role=status]')).toContainText('L and U took', { timeout: 20_000 });
});

test('Cholesky fills L for a bowl and stops at a saddle', async ({ page }) => {
  const { demo, value, caption, cell, pick, step } = await matrixDemo(page, 'cholesky');
  await expect(value('shape')).toHaveText('bowl');
  await step(1);
  await expect(caption).toContainText('√4 = 2');
  await step(-1);
  await expect(caption).toContainText('x = (1, 1)');
  await pick('Saddle');
  await expect(value('shape')).toHaveText('saddle');
  await step(-1);
  await expect(caption).toContainText('√−3');
  await expect(caption).toContainText('Along x = (−2, 1)');
  await expect(demo.locator('td.bad')).toHaveText('−3');
  // The mirror image of a cell changes with it, and 1 · 1 is more than 0.5 · 0.5.
  await cell('A | b row 1 column 2').fill('0.5');
  await expect(cell('A | b row 2 column 1')).toHaveValue('0.5');
  await expect(value('shape')).toHaveText('bowl');
  await pick('Three unknowns');
  await step(-1);
  await expect(caption).toContainText('from the bottom up');
});

test('QR mirrors the columns onto the axes and keeps more digits than AᵀA', async ({ page }) => {
  const { caption, cell, pick, step } = await matrixDemo(page, 'qr');
  await step(1);
  await expect(caption).toContainText('3 long');
  await step(-1);
  await expect(caption).toContainText('x₂ = 1 / 2 = 0.5');
  await pick('Line through three points');
  await step(-1);
  // The best line through (0, 1), (1, 2), (2, 2) is y = 7/6 + x/2.
  await expect(caption).toContainText('= 0.5, then');
  await expect(caption).toContainText('= 1.17');
  await cell('A | b row 3 column 3').fill('3');
  await expect(caption).toContainText('b is reached exactly');

  const exact = await matrixDemo(page, 'qr', 'qr-exact');
  const digits = async (key: string) => Number(await exact.value(key).textContent());
  expect(await digits('mirrors')).toBeGreaterThan((await digits('normal')) + 3);
  await exact.demo.getByLabel(/^Distance/).fill('-9');
  await expect(exact.value('normal')).toHaveText('none');
});

test('SVD: turn, stretch, turn, the sweeps to it, and a picture in layers', async ({ page }) => {
  const { value, caption, cell, pick, step } = await matrixDemo(page, 'svd');
  await pick('Shear');
  await step(1);
  // The golden ratio and its inverse.
  await expect(caption).toContainText('1.62 and 0.618 long');
  await expect(value('angle')).toHaveText('90.0°');
  await pick('Flat: rank 1');
  await expect(value('rank')).toHaveText('1');
  await cell('A row 1 column 1').fill('3');
  await expect(value('rank')).toHaveText('2');

  const steps = await matrixDemo(page, 'svd', 'svd-steps');
  await steps.pick('Rank 2');
  await steps.step(-1);
  await expect(steps.caption).toContainText('the shape is flat');

  const layers = await matrixDemo(page, 'svd', 'svd-layers');
  await layers.pick('Plaid');
  await expect(layers.value('error')).toHaveText('0.0 %');
  await layers.pick('Noise');
  await expect(layers.value('error')).not.toHaveText('0.0 %');
});

test('damping calms the arm when the exact answer explodes', async ({ page }) => {
  const { demo, value, caption, pick, step } = await matrixDemo(page, 'damped');
  const sizes = async () => (await value('size').textContent())!.split(' and ').map(Number);
  const [exact, calm] = await sizes();
  expect(exact).toBeGreaterThan(3 * calm);
  await demo.getByLabel(/^Damping/).fill('0.5');
  expect((await sizes())[1]).toBeLessThan(calm);
  await pick('Parallel columns');
  await expect(value('size')).toContainText('none and');
  await step(-1);
  await expect(caption).toContainText('The answer is');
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
  ] as const) {
    await page.goto(`/mathlib/linear/#sec-${sec}`);
    const card = page.locator(`[data-stepper="${id}"]`);
    await expect(card).toBeVisible();
    await expect(card.locator('.stepper-count')).toContainText('Step 1 /');
    await card.getByRole('button', { name: 'Next' }).click();
    await expect(card.locator('.stepper-count')).toContainText('Step 2 /');
  }
});

/** A demo of a page with `mount.js`: its numbers and its sentence. */
async function openDemo(page: Page, address: string, name: string) {
  await page.goto(`/mathlib/${address}`);
  const demo = page.locator(`[data-demo="${name}"]`);
  await demo.scrollIntoViewIfNeeded();
  await expect(demo).toHaveAttribute('data-state', 'ready');
  const value = (key: string) => demo.locator(`[data-value="${key}"]`);
  return {
    demo,
    value,
    caption: demo.locator('.caption').first(),
    control: (label: RegExp) => demo.getByLabel(label),
    step: (n: number) => demo.locator('.player input').fill(String(n)),
    last: () => demo.locator('.player input').press('End'),
    number: async (key: string) => Number.parseFloat((await value(key).textContent())!.replace('−', '-')),
  };
}

test('FFT: arrows add up to the signal, and butterflies need fewer turns', async ({ page }) => {
  const arrows = await openDemo(page, 'transforms/#sec-fft', 'fft-arrows');
  await arrows.control(/^Signal/).selectOption('waves');
  await arrows.control(/^Arrows/).fill('2');
  await expect(arrows.value('energy')).toHaveText('100%');
  await expect(arrows.value('error')).toHaveText('0');

  const winding = await openDemo(page, 'transforms/#sec-fft', 'fft-winding');
  await winding.step(3);
  await expect(winding.caption).toContainText('its arrow is 0.9 long');
  await winding.step(4);
  await expect(winding.caption).toContainText('this frequency is not in the signal');

  const butterfly = await openDemo(page, 'transforms/#sec-fft', 'fft-butterfly');
  await butterfly.step(13);
  await expect(butterfly.caption).toContainText('This was the last butterfly');
  await expect(butterfly.demo.locator('.bars')).toContainText(/By definition\s*64/);
});

test('FFT: a window keeps a tone that does not fit from leaking', async ({ page }) => {
  const { value, number, control } = await openDemo(page, 'transforms/#sec-fft', 'fft-window');
  const loud = await number('far');
  await control(/^Window/).selectOption('hann');
  await expect.poll(() => number('far')).toBeLessThan(loud - 20);
  await control(/^Window/).selectOption('none');
  await control(/^Turns/).fill('6');
  await expect(value('far')).toHaveText('below −90 dB');
});

test('DCT: patterns rebuild the samples, and a slope needs fewer numbers than with the FFT', async ({ page }) => {
  const patterns = await openDemo(page, 'transforms/#sec-dct', 'dct-patterns');
  await patterns.control(/^Samples/).selectOption('flat');
  await patterns.step(1);
  // Eight times 3, divided by the root of 8.
  await expect(patterns.value('amount')).toHaveText('8.49');
  await expect(patterns.value('error')).toHaveText('0');
  await patterns.control(/^Samples/).selectOption('zigzag');
  await patterns.step(8);
  await expect(patterns.caption).toContainText('nothing is lost');

  const energy = await openDemo(page, 'transforms/#sec-dct', 'dct-energy');
  expect(await energy.number('dct')).toBeLessThan((await energy.number('fft')) / 4);
});

test('wavelets: pairs, the place of a click, and a signal without its noise', async ({ page }) => {
  const steps = await openDemo(page, 'transforms/#sec-wavelet', 'wavelet-steps');
  await steps.step(1);
  await expect(steps.caption).toContainText('6 and 4 have the average 5');
  await steps.demo.getByRole('button', { name: 'Put together again' }).click();
  await steps.step(7);
  await expect(steps.caption).toContainText('5 + 1 = 6');

  const map = await openDemo(page, 'transforms/#sec-wavelet', 'wavelet-map');
  await expect(map.caption).toContainText('Move the click');
  await map.control(/^What happens/).selectOption('step');
  await expect(map.caption).toContainText('Move the step');

  const noise = await openDemo(page, 'transforms/#sec-wavelet', 'wavelet-denoise');
  expect(await noise.number('after')).toBeLessThan((await noise.number('before')) / 2);
  await noise.control(/^Limit/).fill('0');
  await expect(noise.value('stay')).toHaveText('256 of 256');
});

test('camera: the outside view, the picture and the matrices follow the same camera', async ({ page }) => {
  const { demo, value, caption, control } = await openDemo(page, 'camera/', 'outside');
  const picture = () => page.locator('#canvas-camera-own').evaluate((c: HTMLCanvasElement) => c.toDataURL());
  await expect(value('seen')).toContainText(' of 6');
  const before = await picture();

  const outside = page.locator('#canvas-camera-outside');
  const box = (await outside.boundingBox())!;
  let found = false;
  // The camera stands somewhere at the right.
  for (let y = 0.25; y < 0.6 && !found; y += 0.05)
    for (let x = 0.95; x > 0.7 && !found; x -= 0.05) {
      await page.mouse.move(box.x + box.width * x, box.y + box.height * y);
      found = (await outside.evaluate((c) => c.style.cursor)) === 'grab';
    }
  expect(found, 'the camera can be dragged').toBe(true);
  const around = await control(/^Around/).inputValue();
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.8, { steps: 4 });
  await page.mouse.up();
  await expect(control(/^Around/)).not.toHaveValue(around);
  await expect.poll(picture).not.toBe(before);

  await demo.getByRole('button', { name: 'Near plane cuts' }).click();
  await expect(caption).toContainText('near plane goes through the box');
  await demo.getByRole('button', { name: 'Normal' }).click();

  const numbers = page.locator('[data-demo="matrices"]');
  await numbers.scrollIntoViewIfNeeded();
  await expect(numbers).toHaveAttribute('data-state', 'ready');
  // 1 / tan(17°)
  await expect(numbers.locator('table').nth(1)).toContainText('3.27');
  await expect(numbers.locator('.way')).toContainText('% right');
});

test('camera: the frustum becomes a cube, and a close near plane wastes the depth', async ({ page }) => {
  const squeeze = await openDemo(page, 'camera/', 'squeeze');
  await squeeze.demo.getByRole('button', { name: 'Squeeze' }).click();
  await expect(squeeze.caption).toContainText('the near plane is as large as the far plane', { timeout: 15_000 });
  await squeeze.demo.getByRole('button', { name: 'Look along the camera' }).click();
  await expect(squeeze.caption).toContainText('the cube is the picture of the camera');

  const depth = await openDemo(page, 'camera/', 'depth');
  await depth.control(/^Near plane/).fill('2');
  // 2 · 11 · 2 / (11 + 2)
  await expect(depth.value('half')).toHaveText('3.38');
  await depth.control(/^Near plane/).fill('0.2');
  await expect(depth.caption).toContainText('flicker');
});

test('camera: in the orthographic view, everything keeps its size', async ({ page }) => {
  const { demo, value, caption, control } = await openDemo(page, 'camera/#sec-orthographic', 'orthographic');
  await expect(page.locator('h1')).toHaveText('Camera: Orthographic view');
  await expect(value('ratio')).toContainText(/^[4-8]\d% as long$/);
  await demo.getByRole('button', { name: 'Move the eye away' }).click();
  await expect(value('ratio')).toHaveText('equally long', { timeout: 15_000 });
  await expect(value('fov')).toHaveText('0°');
  await demo.getByRole('button', { name: 'Isometric' }).click();
  await expect(caption).toContainText('82%');
  await expect(value('ratio')).toHaveText('equally long');
  await control(/^Distance of the eye/).fill('0.5');
  await expect(value('ratio')).toContainText('% as long');

  // The top view does not know the height of the point, so dragging there leaves it unchanged.
  const views = await openDemo(page, 'camera/#sec-orthographic', 'views');
  const [x, y, z] = [await views.number('x'), await views.number('y'), await views.number('z')];
  const box = (await views.demo.locator('canvas').first().boundingBox())!;
  const at = [box.x + ((x + 3.6) / 8.8) * box.width, box.y + ((z + 6.2) / 8) * box.height];
  await page.mouse.move(at[0], at[1]);
  await page.mouse.down();
  await page.mouse.move(at[0] - box.width / 8.8, at[1] + box.height / 8, { steps: 4 });
  await page.mouse.up();
  await expect.poll(() => views.number('x')).toBeCloseTo(x - 1, 1);
  expect(await views.number('z')).toBeCloseTo(z + 1, 1);
  expect(await views.number('y')).toBe(y);
});

test('camera: the lens switch changes the picture, the matrix and the depth together', async ({ page }) => {
  const { demo, caption } = await openDemo(page, 'camera/', 'outside');
  await demo.getByRole('button', { name: 'Orthographic' }).click();
  await expect(caption).toContainText('Both blue boxes are equally large', { timeout: 15_000 });
  const numbers = page.locator('[data-demo="matrices"]');
  await numbers.scrollIntoViewIfNeeded();
  await expect(numbers.locator('table').nth(1).locator('tr').last()).toHaveText('w = 10.000.000.001.00');
  const depth = page.locator('[data-demo="depth"]');
  await depth.scrollIntoViewIfNeeded();
  await expect(depth.locator('.caption')).toContainText('equal steps in the world');
});

test('simplex: from corner to corner, and both ways to have no answer', async ({ page }) => {
  const { demo, caption, last } = await openDemo(page, 'optimization/#sec-simplex', 'simplex');
  await last();
  await expect(caption).toContainText('4 tables and 4 chairs give 36 of money');
  await expect(demo.locator('.tableau .goal')).not.toContainText('−');
  await demo.getByRole('button', { name: 'No solution' }).click();
  await last();
  await expect(caption).toContainText('there is no solution');
  await demo.getByRole('button', { name: 'No limit' }).click();
  await last();
  await expect(caption).toContainText('no limit');

  const body = await openDemo(page, 'optimization/#sec-simplex', 'simplex-body');
  await body.demo.getByRole('button', { name: 'The longest walk' }).click();
  await body.last();
  await expect(body.demo.locator('.player')).toContainText('Step 7 of 7');
  await expect(body.caption).toContainText('Corner 8 of 8');
});

test('line search: a stricter condition needs more tries, and a fixed factor can climb', async ({ page }) => {
  const { demo, control, last, caption } = await openDemo(page, 'optimization/#sec-linesearch', 'linesearch');
  const tries = async () => Number((await demo.locator('.player').textContent())!.match(/of (\d+)/)![1]);
  await control(/Part of the promise/).fill('0.1');
  const few = await tries();
  await control(/Part of the promise/).fill('0.95');
  expect(await tries()).toBeGreaterThan(few);
  await last();
  await expect(caption).toContainText('is low enough');

  const walk = await openDemo(page, 'optimization/#sec-linesearch', 'linesearch-walk');
  await walk.last();
  await expect(walk.caption).toContainText('higher and higher');
});

test('particle swarm: the common best place only gets lower', async ({ page }) => {
  const { demo } = await openDemo(page, 'optimization/#sec-pso', 'pso');
  await demo.getByText('Show the numbers').click();
  // Tiny heights are written with a power of ten.
  const heights = (await demo.locator('details tbody tr td:nth-child(2)').allTextContents()).map((v) => Number(v) || 0);
  expect(heights[0]).toBeGreaterThan(5);
  expect(heights).toEqual([...heights].sort((a, b) => b - a));
  expect(heights.at(-1)).toBeLessThan(2);
});

test('Levenberg-Marquardt: damping shortens the step, and bad tries are thrown away', async ({ page }) => {
  const damping = await openDemo(page, 'optimization/#sec-lm', 'lm-damping');
  await damping.control(/Damping/).fill('1');
  const before = await damping.number('sum');
  expect(await damping.number('next')).toBeLessThan(before);
  await expect(damping.caption).toContainText('Strong damping');
  await damping.control(/Damping/).fill('-3');
  await expect(damping.caption).toContainText('this step is not taken');

  const { last, caption, number } = await openDemo(page, 'optimization/#sec-lm', 'lm');
  const start = await number('sum');
  await last();
  await expect(caption).toContainText(/Done after \d+ tries, and [1-9]/);
  expect(await number('sum')).toBeLessThan(start / 50);
});

test('L-BFGS-B: the walk along the walls ends lower than moving back at the end', async ({ page }) => {
  const { last, caption, number } = await openDemo(page, 'optimization/#sec-lbfgsb', 'lbfgsb');
  await last();
  await expect(caption).toContainText('Downhill is behind the right wall');
  expect(await number('height')).toBeLessThan(await number('naive'));

  const net = await openDemo(page, 'optimization/#sec-lbfgsb', 'lbfgsb-net');
  await net.last();
  await expect(net.caption).toContainText('Tight');
  expect(await net.number('energy')).toBeLessThan(await net.number('naive'));
  await net.demo.getByRole('button', { name: 'Cloth' }).click();
  await expect(net.value('unknowns')).toHaveText('713');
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
