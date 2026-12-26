import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  kmeans: 'kmeans',
  'kmeans-start': 'kmeans',
  'kmeans-colors': 'kmeans',
  'gaussian-mixture': 'gaussian-mixture',
  'gaussian-mixture-line': 'gaussian-mixture',
  'gaussian-mixture-space': 'gaussian-mixture',
});

/** Moves the slider of a player to its last step. */
async function finish(demo: Locator) {
  const slider = demo.locator('.player input[type=range]');
  await set(slider, (await slider.getAttribute('max'))!);
  await drawn(demo.page());
}

const press = async (demo: Locator, name: string) => {
  await demo.getByRole('button', { name, exact: true }).click();
  await drawn(demo.page());
};

/** The second column of the table below a line chart. */
async function curve(demo: Locator) {
  const cells = await demo.locator('.chart tbody tr td:nth-child(2)').allTextContents();
  return cells.map((text) => number(text));
}

test('kmeans: the spread falls, and the bounds save distances', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kmeans');
  const spreads = await curve(demo);
  expect(spreads.length).toBeGreaterThan(3);
  for (let i = 1; i < spreads.length; i++) expect(spreads[i]).toBeLessThanOrEqual(spreads[i - 1]);
  await finish(demo);
  await expect(read('round')).toHaveText('6 of 6');
  await expect(read('changed')).toHaveText('0');
  await expect(read('all')).toHaveText('3240');
  expect(number(await read('work').textContent())).toBeLessThan(1620);
  await press(demo, 'Two moons');
  await finish(demo);
  await expect(demo.locator('.caption')).toContainText('No center can hold a moon together');
});

test('kmeans: the keyboard moves a center, and the bounds are shown', async ({ page }) => {
  const { demo } = await openDemo(page, 'kmeans');
  await finish(demo);
  await demo.locator('canvas').focus();
  await page.keyboard.press('2');
  await page.keyboard.press('ArrowRight');
  await expect(demo.locator('.caption')).toContainText('You moved something');
  await demo.getByLabel('Show the bounds').check();
  await expect(demo.locator('.caption')).toContainText('The bounds skip 0 of 180 points');
  await finish(demo);
  const skipped = (await demo.locator('.caption').textContent())!.match(/skip (\d+) of 180/)!;
  expect(Number(skipped[1])).toBeGreaterThan(120);
});

test('kmeans-start: k-means++ finds all groups much more often', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'kmeans', 'kmeans-start');
  await expect(read('runs')).toHaveText('500', { timeout: 60_000 });
  expect(number(await read('random').textContent())).toBeLessThan(10);
  expect(number(await read('careful').textContent())).toBeGreaterThan(40);
  const [random, careful] = [await read('randomAverage').textContent(), await read('carefulAverage').textContent()];
  expect(number(random)).toBeGreaterThan(2 * number(careful));
  await finish(demo);
  await expect(demo.locator('.caption')).toContainText('The spread with random points is 2.86 times as large');
});

test('kmeans-colors: eight colors need 3 bits, and few distances', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kmeans', 'kmeans-colors');
  await expect(read('size')).toHaveText('3 instead of 24 bits per pixel');
  // The page says 14%.
  await expect(read('work')).toHaveText(/^14% of /);
  await expect(read('plain')).toHaveText(/ ms$/);
  const eight = number(await read('error').textContent());
  await set(demo.getByRole('slider', { name: 'Colors' }), '2');
  await expect(read('size')).toHaveText('1 instead of 24 bits per pixel');
  expect(number(await read('error').textContent())).toBeGreaterThan(1.8 * eight);
  await expect(demo.getByRole('heading', { name: 'After: 2 colors' })).toBeVisible();
});

test('gaussian-mixture: the likelihood only rises, and a point is shared', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian-mixture');
  for (const name of ['Two long groups', 'One inside the other', 'One large, two small', 'Three shapes']) {
    await press(demo, name);
    const growth = await curve(demo);
    expect(growth.length).toBeGreaterThan(5);
    for (let i = 1; i < growth.length; i++) expect(growth[i]).toBeGreaterThanOrEqual(growth[i - 1]);
    expect(growth.at(-1)).toBeGreaterThan(100);
  }
  await press(demo, 'Two long groups');
  await finish(demo);
  await expect(read('point')).toHaveText('65% group 1, 35% group 2');
  await expect(read('means')).toHaveText('100% group 1');
  await expect(demo.locator('.caption')).toContainText('The bells have turned and lie along them');
  // The left arrow key marks another point.
  await demo.locator('canvas').nth(1).focus();
  await page.keyboard.press('ArrowLeft');
  await expect(read('point')).not.toHaveText('65% group 1, 35% group 2');
});

test('gaussian-mixture-line: the shares follow the formula, and narrow bells are k-means', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian-mixture', 'gaussian-mixture-line');
  await finish(demo);
  const row = async (name: string) => {
    const cells = demo.locator('.shares tr').filter({ has: page.getByRole('rowheader', { name, exact: true }) }).locator('td');
    return (await cells.allTextContents()).map(Number.parseFloat);
  };
  const [weights, densities, shares] = [await row('Weight w'), await row('Density N(x)'), await row('Share')];
  const products = weights.map((w, j) => w * densities[j]);
  const total = products.reduce((a, b) => a + b, 0);
  shares.forEach((share, j) => expect(Math.abs(share - (100 * products[j]) / total)).toBeLessThan(0.5));
  expect(Math.max(...shares)).toBeLessThan(70);
  await press(demo, 'Equal bells');
  await expect(demo.locator('.caption')).toContainText('the same width');
  await set(demo.getByLabel('Width of all bells'), '0.05');
  await expect(read('formula')).toContainText('= 100.0%');
  await expect(demo.locator('.caption')).toContainText('That is what k-means does');
});

test('gaussian-mixture-space: EM finds the weights that made the points', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian-mixture', 'gaussian-mixture-space');
  await expect(read('weights')).toHaveText('33%, 33%, 33%');
  await finish(demo);
  await expect(read('weights')).toHaveText('40%, 35%, 25%');
  for (const bells of ['1', '5']) {
    await set(demo.getByRole('slider', { name: 'Bells' }), bells);
    await finish(demo);
    expect((await read('weights').textContent())!.split(',')).toHaveLength(Number(bells));
    expect(number(await read('gain').textContent())).toBeGreaterThan(0);
  }
});
