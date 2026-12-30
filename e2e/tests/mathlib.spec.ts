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
    'vector', 'storage', 'matrix', 'matrix-large', 'matrix-vector',
    'solve', 'lu', 'cholesky', 'qr', 'svd', 'damped', 'sparse', 'precision',
  ],
  numerical: ['roots', 'quadrature', 'diff', 'ode', 'interpolation'],
  speed: ['lanes', 'trip'],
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
    pick: (label: string) => demo.getByRole('button', { name: label, exact: true }).click(),
    step: (n: number) => demo.locator('.player input').fill(String(n)),
    last: () => demo.locator('.player input').press('End'),
    async number(key: string) {
      await expect(value(key)).toHaveText(/\d/);
      return Number.parseFloat((await value(key).textContent())!.replace('−', '-'));
    },
  };
}

test('DBSCAN: groups of any shape, and none that fits dense and thin ones together', async ({ page }) => {
  const { value, last, pick, control, caption } = await openDemo(page, 'ml/#sec-dbscan', 'dbscan');
  await last();
  await expect(value('groups')).toHaveText('2');
  await expect(value('noise')).toHaveText('5');
  await pick('3D');
  await control(/^Points in a circle/).fill('12');
  await expect(value('groups')).toHaveText('0');
  await pick('Dense and thin');
  await last();
  await expect(caption).toContainText('no radius finds all three');

  const both = await openDemo(page, 'ml/#sec-dbscan', 'dbscan-kmeans');
  await expect(both.demo.locator('.caption').last()).toContainText('2 groups, 5 noise');
});

test('PCA: no line and no plane keeps more than the best one', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { pick, number, control, value } = await openDemo(page, 'ml/#sec-pca', 'pca');
  for (const [dimension, slider, button] of [['2D', /^Angle/, 'Best line'], ['3D', /^Tilt/, 'Best plane']] as const) {
    await pick(dimension);
    for (const place of ['0', '40', '90', '130']) {
      await control(slider).fill(place);
      expect(await number('kept')).toBeLessThanOrEqual(await number('most'));
    }
    await pick(button);
    await expect(value('kept')).toHaveText((await value('most').textContent())!);
  }

  const leaves = await openDemo(page, 'ml/#sec-pca', 'pca-steps');
  await leaves.last();
  await expect(leaves.caption).toContainText(/One number per leaf instead of two, and 96\s%/);
  await leaves.pick('3D');
  await expect(leaves.caption).toContainText(/Two numbers per leaf instead of three, and 97\s%/);
});

test('SVM: only the points at the edge of the street hold it', async ({ page }) => {
  const { demo, value, last, caption } = await openDemo(page, 'ml/#sec-svm', 'svm');
  await last();
  await expect(value('vectors')).toHaveText('3 of 32');
  const width = (await value('width').textContent())!;
  const map = demo.locator('canvas').first();
  await map.scrollIntoViewIfNeeded();
  const box = (await map.boundingBox())!;
  const scale = Math.min(box.width / 12.3, box.height / 8.3);
  const at = ([x, y]: number[]) => [box.x + box.width / 2 + scale * (x - 6), box.y + box.height / 2 - scale * (y - 4)] as const;
  const drag = async (from: number[], to: number[]) => {
    await page.mouse.move(...at(from));
    await page.mouse.down();
    await page.mouse.move(...at(to), { steps: 5 });
    await page.mouse.up();
  };
  await drag([2.03, 4.65], [1, 7]);
  await expect(caption).toContainText('This point has the weight 0');
  await expect(value('width')).toHaveText(width);
  await drag([4.43, 4.47], [5.6, 4.4]);
  await expect(caption).toContainText('This point is a support vector');
  await expect(value('width')).not.toHaveText(width);
});

test('SVM: a landscape of bumps goes around a ring', async ({ page }) => {
  const { value, last, pick, control, caption } = await openDemo(page, 'ml/#sec-svm', 'svm-rbf');
  await last();
  await expect(value('wrong')).toHaveText('0');
  await expect(value('vectors')).toHaveText('14 of 52');
  await pick('2D');
  await control(/^Width of a bump/).fill('-0.8');
  await expect(caption).toContainText('by heart');
});

test('distance: one number leads from the streets to the chess king', async ({ page }) => {
  const { demo, value, caption, pick } = await openDemo(page, 'distance/', 'ways');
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
  const { demo, value, pick } = await openDemo(page, 'distance/', 'angle');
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
  const { demo, caption, pick } = await openDemo(page, 'distance/', 'nearest');
  const winner = (row: string) => demo.locator(`[data-row="${row}"] .winner`);
  for (const [row, far] of Object.entries({ streets: '3.20', straight: '2.95', king: '2.30', angle: '0.00' })) await expect(winner(row)).toHaveText(far);
  await pick('Along streets');
  await expect(caption).toContainText('nearest to A');
  await pick('3D');
  await pick('Angle');
  await expect(caption).toContainText('D lies most in your direction');
});

test('noise: it is 0 at a corner, and an arrow turns the ground there', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, step, pick } = await openDemo(page, 'noise/', 'corners');
  const height = (row: string) => demo.getByRole('row', { name: row }).getByRole('cell').last();
  await step(8);
  await expect(height('Both')).toHaveText('−0.42');
  await pick('2D');
  const map = demo.locator('canvas').first();
  await map.scrollIntoViewIfNeeded();
  const box = (await map.boundingBox())!;
  const scale = Math.min(box.width / 4.6, box.height / 3.44);
  const at = (x: number, y: number) => [box.x + box.width / 2 + scale * (x - 52), box.y + box.height / 2 - scale * (y - 36.5)] as const;
  // The arrow of the lower left corner points to the left. Turn it up.
  await page.mouse.move(...at(50.6, 36));
  await page.mouse.down();
  await page.mouse.move(...at(51, 36.8), { steps: 5 });
  await page.mouse.up();
  await expect(height('Lower left')).toHaveText('+0.30');
  await demo.getByRole('button', { name: 'Turn all arrows back' }).click();
  await expect(height('Both')).toHaveText('−0.42');
  await map.focus();
  for (const [key, times] of [['ArrowLeft', 7], ['ArrowDown', 6]] as const) for (let i = 0; i < times; i++) await page.keyboard.press(key);
  await expect(height('Both')).toHaveText(/0\.0[01]$/);
});

test('noise: layers add up, and grids that are twice as fine share their corners', async ({ page }) => {
  const { demo, caption, control, last } = await openDemo(page, 'noise/', 'octaves');
  await last();
  await expect(caption).toContainText('exactly twice as fine');
  await control(/^Lacunarity/).fill('2.03');
  await expect(caption).toContainText('After 6 layers');
  await expect(caption).not.toContainText('exactly twice as fine');
  await control(/^Octaves/).fill('4');
  await expect(demo.locator('.layer-tiles button:visible')).toHaveCount(4);
});

test('heightmap: the same steps for few and many points, and a brush', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, value, step, control, pick } = await openDemo(page, 'viz/', 'heights');
  await step(1);
  await expect(value('triangles')).toHaveText('384');
  await step(5);
  await expect(value('points')).toHaveText('3,185');
  await step(4);
  await expect(value('points')).toHaveText('221');
  await control(/^Heights/).selectOption('flat');
  // The sun is 50° high, and the sine of it is 0.77.
  await expect(value('light')).toHaveText('77% to 77%');
  await pick('2D');
  await pick('Raise');
  const map = demo.locator('canvas').first();
  await map.scrollIntoViewIfNeeded();
  const box = (await map.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(value('light')).not.toHaveText('77% to 77%');
  await page.mouse.up();
  await control(/^Heights/).selectOption('hills');
  await control(/^Heights/).selectOption('flat');
  await expect(value('light')).toHaveText('77% to 77%');
});

test('heightmap: the neighbors make the normal, and the angle to the sun the light', async ({ page }) => {
  const { value, caption, pick } = await openDemo(page, 'viz/', 'normal');
  await expect(value('across')).toHaveText('−0.50');
  await expect(value('light')).toHaveText('60%');
  await pick('3D');
  await expect(value('along')).toHaveText('0.20');
  await pick('Peak');
  await expect(value('across')).toHaveText('0.00');
  await pick('Away from the sun');
  await expect(value('light')).toHaveText('0%');
  await expect(caption).toContainText('No light');
});

test('Monte Carlo: π from a disk and from a ball, and the same seed gives the same run', async ({ page }) => {
  const { value, number, caption, step, last, pick, control } = await openDemo(page, 'monte_carlo/', 'darts');
  await step(1);
  await expect(caption).toContainText(/Point 1: x = .* So x² \+ y² = /);
  await step(12);
  const first = await value('pi').textContent();
  await control(/^Seed/).fill('2');
  await expect(value('pi')).not.toHaveText(first!);
  await control(/^Seed/).fill('1');
  await expect(value('pi')).toHaveText(first!);
  await last();
  await expect(value('points')).toHaveText('1,000,000');
  expect(Math.abs((await number('pi')) - Math.PI)).toBeLessThan(0.007);
  await pick('3D');
  // A ball fills π/6 of its cube.
  await expect.poll(() => number('share')).toBeLessThan(52.7);
  expect(await number('share')).toBeGreaterThan(52);
  expect(Math.abs((await number('pi')) - Math.PI)).toBeLessThan(0.012);
});

test('Monte Carlo: an average height gives the area and the volume', async ({ page }) => {
  const { number, last, pick } = await openDemo(page, 'monte_carlo/', 'average');
  await last();
  const close = async () => Math.abs((await number('estimate')) / (await number('truth')) - 1);
  expect(await close()).toBeLessThan(0.02);
  const hill = await number('band');
  await pick('3D');
  await expect.poll(() => number('truth')).toBeGreaterThan(4);
  expect(await close()).toBeLessThan(0.03);
  await pick('2D');
  await pick('Narrow peak');
  await expect.poll(() => number('truth')).toBeLessThan(1);
  expect(await number('band')).toBeGreaterThan(1.5 * hill);
});

test('Monte Carlo: a grid runs out of places in many dimensions', async ({ page }) => {
  const { demo, pick } = await openDemo(page, 'monte_carlo/', 'dimensions');
  await expect(demo.getByRole('heading', { name: 'Grid: 8 different values of x' })).toBeVisible();
  await pick('3D');
  await expect(demo.getByRole('heading', { name: 'Grid: 4 different values of x' })).toBeVisible();
  await expect(demo.getByRole('heading', { name: 'Random: 64 different values of x' })).toBeVisible();
  await pick('1,000 points');
  await expect(demo.locator('.caption').last()).toContainText('the grid has only 1 on each side');
});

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

test('gpu: the workers add up the product layer by layer', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, value, caption, control, step, last, pick } = await openDemo(page, 'gpu/', 'cube');
  const sum = demo.locator('.worker output');
  await expect(value('steps')).toHaveText('4 instead of 64');
  await expect(value('reads')).toHaveText('64 instead of 128');
  // Row 2 of A is 1 2 4 2, and column 3 of B is 3 4 1 3.
  await step(1);
  await expect(caption).toContainText('columns 1 to 2 of A');
  await expect(sum).toHaveText('0');
  await step(3);
  await expect(caption).toContainText('all 16 workers multiply at the same time');
  await expect(sum).toHaveText('11');
  await last();
  await expect(sum).toHaveText('21');
  await control(/^Workers in a group/).selectOption('1');
  await expect(value('reads')).toHaveText('128');
  await control(/^Size of the matrices/).selectOption('6');
  await control(/^Workers in a group/).selectOption('4');
  await expect(value('workers')).toHaveText('36, and 28 without work');

  // Flat, B stands above C. A tap on its first number changes the worker for row 1, column 1.
  await control(/^Size of the matrices/).selectOption('4');
  await pick('2D');
  const box = (await demo.locator('canvas').boundingBox())!;
  const worker = demo.locator('.worker');
  await expect(async () => {
    await demo.locator('canvas').click({ position: { x: 0.545 * box.width, y: 0.6 * box.height } });
    await expect(worker).toContainText('row 1, column 1', { timeout: 500 });
  }).toPass();
  await expect(worker).toContainText('3 · 4 +');
  await demo.locator('canvas').click({ position: { x: 0.545 * box.width, y: 0.12 * box.height } });
  await expect(worker).toContainText('3 · 5 +');
});

test('gpu: the library is measured on the processor, and says that there is no card', async ({ page }) => {
  test.slow();
  const { demo, caption } = await openDemo(page, 'gpu/', 'product-time');
  await expect(demo).toHaveAttribute('data-measured', 'all', { timeout: 80_000 });
  await expect(demo).toHaveAttribute('data-card', 'no');
  await expect(caption).toContainText('This browser has no access to a graphics card');
});

test('speed: lanes need fewer instructions, and the rest and the sum cost some', async ({ page }) => {
  const { demo, caption, control, last, pick } = await openDemo(page, 'speed/#sec-lanes', 'lanes');
  const counts = demo.locator('[data-value="done"]');
  const both = async (one: string, four: string) => {
    await last();
    await expect(counts).toHaveText([`${one} of ${one}`, `${four} of ${four}`]);
  };
  await both('10', '4');
  await expect(caption).toContainText('2.5 times fewer');
  await pick('f64');
  await both('10', '6');
  await pick('f32');
  await pick('Dot product');
  await both('20', '14');
  await pick('Scale');
  await control(/^Numbers in each list/).fill('3');
  await both('3', '3');
  await expect(caption).toContainText('do not fill the lanes');
});

test('speed: the loops of the library are measured', async ({ page }) => {
  test.slow();
  const { demo, caption } = await openDemo(page, 'speed/#sec-lanes', 'lanes-time');
  await expect(demo).toHaveAttribute('data-measured', 'all', { timeout: 80_000 });
  await expect(caption).toHaveText(/^With 1,024 numbers, compared to one at a time, the loop with lanes is .+ of its best speed\.$/);
});

test('speed: a trip pays off for long lists with much work', async ({ page }) => {
  const { demo, value, caption, control, pick } = await openDemo(page, 'speed/#sec-trip', 'trip');
  await pick('1 addition');
  await control(/^Numbers in each list/).fill('12');
  await expect(caption).toHaveText(/^The trip does not pay off.+ no list in this table is long enough\.$/);
  await pick('1,000 additions');
  await expect(caption).toContainText('The trip pays off');
  await expect(value('copying')).toHaveText(/^\d+% of the trip$/);
  await control(/^Numbers in each list/).fill('0');
  await expect(caption).toContainText('The trip does not pay off');
  // The last field of the first line of the table.
  const map = demo.locator('canvas').nth(1);
  const box = (await map.boundingBox())!;
  await map.click({ position: { x: box.width - 30, y: 20 } });
  await expect(demo.getByRole('button', { name: '1 addition', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(demo.locator('output')).toHaveText('4.2 million');
});

test('speed: without a card, the page shows a curve of another computer', async ({ page }) => {
  test.slow();
  const { demo, caption } = await openDemo(page, 'speed/#sec-trip', 'trip-time');
  await expect(demo).toHaveAttribute('data-measured', 'all', { timeout: 80_000 });
  await expect(caption).toContainText('This browser has no access to a graphics card');
  await expect(demo.locator('.legend')).toContainText('Graphics card of another computer');
});

test('graph: Dijkstra finds the fastest way, and follows a changed road and a moved place', async ({ page }) => {
  const { demo, value, number, caption, control, step, last } = await openDemo(page, 'graph/#sec-graph', 'dijkstra');
  await expect(page.locator('h1')).toHaveText('Graph: Shortest path');
  await step(4);
  await expect(caption).toContainText('D is the nearest place in the list, so its 11 minutes are final.');
  await last();
  await expect(value('way')).toHaveText('A C F H I');
  await expect(value('minutes')).toHaveText('23');
  // The road from A to D takes 1 minute instead of 12.
  await control(/^Its minutes/).fill('1');
  await last();
  await expect(value('way')).toHaveText('A D F H I');
  await expect(value('minutes')).toHaveText('18');

  const stage = demo.locator('canvas');
  await stage.scrollIntoViewIfNeeded();
  const box = (await stage.boundingBox())!;
  const scale = Math.min(box.width / 10.8, box.height / 6.4);
  const at = (x: number, y: number) => [box.x + box.width / 2 + scale * x, box.y + box.height / 2 - scale * y] as const;
  await page.mouse.move(...at(4.7, 0.2));
  await page.mouse.down();
  await page.mouse.move(...at(3.5, -1), { steps: 4 });
  await page.mouse.up();
  await last();
  expect(await number('minutes')).toBeLessThan(18);

  const negative = await openDemo(page, 'graph/#sec-graph', 'dijkstra-negative');
  await negative.step(3);
  await expect(negative.caption).toContainText('B takes 5 − 4 = 1, and it was already done with 2');
  await negative.control(/^Length of the road/).fill('6');
  await negative.last();
  await expect(negative.caption).toContainText('Every place was taken out only once.');
});

test('graph: the robot repairs its plan with less work than new searches', async ({ page }) => {
  const { demo, number, control, caption, pick, last } = await openDemo(page, 'graph/#sec-grid-pathfinding', 'robot');
  for (const map of ['rooms', 'trap', 'rocks']) {
    await control(/^Map/).selectOption(map);
    await last();
    await expect(caption).toContainText('The robot has arrived.');
    expect(await number('repair')).toBeLessThan(0.7 * (await number('again')));
  }
  // The text says that this map is a bad one for repairs.
  await control(/^Map/).selectOption('door');
  await last();
  await expect(caption).toContainText('The robot has arrived.');
  expect(await number('repair')).toBeGreaterThan(await number('again'));

  // Without a surprise, there is only the first search, until somebody paints a wall on the way.
  await control(/^Map/).selectOption('empty');
  await last();
  expect(await number('repair')).toBe(await number('again'));
  await pick('2D');
  await page.waitForTimeout(1200);
  const stage = demo.locator('canvas').first();
  const box = (await stage.boundingBox())!;
  const scale = Math.min(box.width / 22.7, box.height / 13.7);
  await stage.click({ position: { x: box.width / 2 - 0.5 * scale, y: box.height / 2 } });
  await last();
  await expect(caption).toContainText('The robot has arrived.');
  expect(await number('repair')).toBeLessThan(await number('again'));

  const repair = await openDemo(page, 'graph/#sec-grid-pathfinding', 'repair');
  await expect(repair.caption).toContainText('The robot sees a new wall.');
  await repair.last();
  await expect(repair.caption).toContainText('the search stops: 10 steps.');
});

test('graph: the order decides how many colors a map gets', async ({ page }) => {
  const { demo, value, caption, control, pick, step, last } = await openDemo(page, 'graph/#sec-graph-coloring', 'coloring');
  await expect(value('order')).toHaveText('4 colors');
  await expect(value('dsatur')).toHaveText('2 colors');
  await pick('DSatur');
  await last();
  await expect(caption).toContainText('All done with 2 colors.');

  // The country at the back is the outer ring of the flat map.
  await pick('2D');
  await step(0);
  const box = (await demo.locator('canvas').boundingBox())!;
  const scale = Math.min(box.width / 5.5, box.height / 4.9);
  await page.waitForTimeout(1200);
  await demo.locator('canvas').click({ position: { x: box.width / 2, y: box.height / 2 + 2.1 * scale } });
  await expect(caption).toContainText('B is next in the order. It touches no color yet');

  await control(/^Map/).selectOption('donut');
  await expect(value('order')).toHaveText('7 colors');
  await expect(value('dsatur')).toHaveText('7 colors');

  const table = await openDemo(page, 'graph/#sec-graph-coloring', 'timetable');
  await expect(table.caption).toContainText('3 hours.');
  await table.control(/^Ada takes Chess/).check();
  await expect(table.caption).toContainText('4 hours. Fewer are not possible, because Ada takes 4 courses.');
});

test('graph: BFS finds the shortest way and DFS a longer one', async ({ page }) => {
  const { value, control, last, demo } = await openDemo(page, 'graph/#sec-graph-tree', 'traversal');
  const ways = async () => (await value('way').allTextContents()).map((way) => Number.parseInt(way));
  for (const map of ['maze', 'rooms', 'open']) {
    await control(/^Map/).selectOption(map);
    await last();
    const [bfs, dfs] = await ways();
    expect(bfs).toBeLessThan(dfs);
    if (map === 'open') expect(bfs).toBe(16);
  }
  // A queue has at most two different numbers, one step apart.
  await demo.locator('.player input').fill('60');
  const queue = (await demo.locator('.queue li:not(.rest)').allTextContents()).map(Number);
  expect(Math.max(...queue) - Math.min(...queue)).toBeLessThanOrEqual(1);

  const folders = await openDemo(page, 'graph/#sec-graph-tree', 'folders');
  await folders.last();
  await expect(folders.caption).toContainText('62 MB');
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
