import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'blue-darts': 'blue-noise', 'blue-waves': 'blue-noise', 'blue-dither': 'blue-noise' });

test('blue-darts: the square fills until no point is active', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'blue-noise', 'blue-darts');
  await set(demo.getByRole('slider', { name: /^Steps/ }), '200');
  await set(demo.getByRole('slider', { name: /^Smallest distance/ }), '0.2');
  await expect(demo).toContainText('the square is full', { timeout: 15_000 });
  await expect(read('active')).toHaveText('0');
  // Between the 0.6 / r² that this method reaches and the densest order of all.
  const points = number(await read('points').textContent());
  expect(points).toBeGreaterThan(12);
  expect(points).toBeLessThan(29);
  await demo.getByRole('button', { name: 'Start again' }).click();
  await demo.getByRole('button', { name: 'Stop' }).click();
  const tried = number(await read('thrown').textContent());
  await demo.getByRole('button', { name: 'One step' }).click();
  expect(number(await read('thrown').textContent())).toBeGreaterThan(tried);
});

test('blue-waves: the three kinds of points look different', async ({ page }) => {
  const { demo } = await openDemo(page, 'blue-noise', 'blue-waves');
  const pictures = new Set<string>();
  for (const [name, text] of [['By chance', 'clumps and holes'], ['One in each square', 'two neighbors can still meet'], ['Blue noise', 'The middle is empty']]) {
    await demo.getByRole('button', { name, exact: true }).click();
    await expect(demo).toContainText(text);
    await drawn(page);
    pictures.add(await snapshot(demo));
  }
  expect(pictures.size).toBe(3);
  await demo.getByText('Show the numbers').click();
  await expect(demo.locator('table').getByRole('columnheader')).toHaveCount(4);
});

test('blue-dither: blue noise keeps the shades better than chance', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'blue-noise', 'blue-dither');
  const errors: Record<string, number> = {};
  for (const picture of ['lighthouse', 'ramp']) {
    await set(demo.getByRole('combobox', { name: 'Picture' }), picture);
    for (const name of ['Half', 'By chance', 'Regular grid', 'Blue noise', 'Hand on the error']) {
      await demo.getByRole('button', { name, exact: true }).click();
      errors[name] = number(await read('error').textContent());
    }
    expect(errors['Half']).toBeGreaterThan(10);
    expect(errors['By chance']).toBeGreaterThan(2 * errors['Blue noise']);
    expect(errors['Blue noise']).toBeLessThan(4);
  }
  // The original covers the whole picture, so the way to draw does not matter.
  await set(demo.getByRole('slider', { name: /^Original/ }), '100');
  const original = await snapshot(demo);
  await demo.getByRole('button', { name: 'Half', exact: true }).click();
  await drawn(page);
  expect(await snapshot(demo)).toBe(original);
});
