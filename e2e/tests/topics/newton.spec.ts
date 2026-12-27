import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ newton: 'newton', 'newton-bowl': 'newton', 'newton-map': 'newton' });

test('newton: the right digits double', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'newton', 'newton');
  const step = demo.getByRole('slider', { name: 'Jump' });
  await step.press('End');
  const digits = [];
  for (const jump of [4, 5, 6]) digits.push(number(await read(`digits-${jump}`).textContent()));
  expect(digits[1]).toBeGreaterThanOrEqual(2 * digits[0]);
  expect(digits[2]).toBeGreaterThanOrEqual(2 * digits[1]);
  await expect(read('place-7')).toContainText('0.69314718055994');
  await expect(demo).toContainText('a lowest point');
});

test('newton: the plain method can end on a hill, and the safe one does not', async ({ page }) => {
  const { demo } = await openDemo(page, 'newton', 'newton');
  await demo.getByRole('button', { name: 'Two valleys' }).click();
  await demo.getByRole('slider', { name: 'Jump' }).press('End');
  await expect(demo).toContainText('the top of a hill');
  await set(demo.getByLabel('Method'), 'safe');
  await demo.getByRole('slider', { name: 'Jump' }).press('End');
  await expect(demo).toContainText('a lowest point');
});

test('newton: on the funnel, a start beyond 1 flies away', async ({ page }) => {
  const { demo } = await openDemo(page, 'newton', 'newton');
  await demo.getByRole('button', { name: 'A wide funnel' }).click();
  await demo.getByRole('slider', { name: 'Jump' }).press('End');
  await expect(demo).toContainText('left for good');
  await set(demo.getByLabel('Start'), '0.8');
  await demo.getByRole('slider', { name: 'Jump' }).press('End');
  await expect(demo).toContainText('a lowest point');
});

test('newton-bowl: curvature saves many jumps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'newton', 'newton-bowl');
  const jumps = async (method: string) => {
    await demo.getByRole('button', { name: method, exact: true }).click();
    return number(await read('jumps').textContent());
  };
  const [newton, bfgs, downhill] = [await jumps('Newton'), await jumps('BFGS'), await jumps('Only downhill')];
  expect(newton).toBeLessThan(15);
  expect(bfgs).toBeLessThan(30);
  expect(downhill).toBeGreaterThan(100);
});

test('newton-bowl: only plain Newton ends where it still goes down', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'newton', 'newton-bowl');
  await set(demo.getByLabel('Landscape', { exact: true }), 'hills');
  await expect(read('kind')).toHaveText('a pass or a peak');
  await demo.getByRole('button', { name: 'Safe Newton' }).click();
  await expect(read('kind')).toHaveText('a valley');
});

test('newton-map: the safe version leaves no start on a pass', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'newton', 'newton-map');
  await expect(read('valley')).toHaveCount(4);
  await expect.poll(async () => number(await read('pass').textContent()), { timeout: 15_000 }).toBeGreaterThan(20);
  await demo.getByRole('button', { name: 'Safe Newton' }).click();
  await expect(read('pass')).toHaveCount(0);
  await expect
    .poll(async () => (await read('valley').allTextContents()).reduce((sum, text) => sum + number(text), 0))
    .toBeGreaterThan(99.7);
});
