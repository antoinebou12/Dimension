import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'b-spline-hats': 'b-spline', 'b-spline-sheet': 'b-spline', 'b-spline-round': 'b-spline' });

test('b-spline-hats: the degree says how many points pull', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-spline', 'b-spline-hats');
  await set(demo.getByRole('slider', { name: /^Place/ }), '35');
  for (const degree of ['1', '2', '3']) {
    await set(demo.getByRole('slider', { name: /^Degree/ }), degree);
    await expect(read('pull')).toHaveText(String(Number(degree) + 1));
    await expect(read('sum')).toHaveText('100 %');
  }
  // At both ends the curve goes through the last point.
  await set(demo.getByRole('slider', { name: /^Place/ }), '100');
  await expect(read('pull')).toHaveText('1');
  await expect(demo).toContainText('goes right through it');
});

test('b-spline-hats: a new knot adds a point and keeps the curve', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-spline', 'b-spline-hats');
  await set(demo.getByRole('slider', { name: /^Place/ }), '40');
  for (const count of ['11', '12', '13']) {
    await demo.getByRole('button', { name: 'Add a knot here' }).click();
    await expect(read('count')).toHaveText(count);
  }
  await expect(demo).toContainText('The curve is the same as before');
  await demo.getByRole('button', { name: 'Add a knot here' }).click();
  await expect(demo).toContainText('No more knots fit');
  await expect(read('count')).toHaveText('13');
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('count')).toHaveText('10');
});

test('b-spline-hats: at a triple knot the curve goes through a point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-spline', 'b-spline-hats');
  await set(demo.getByRole('combobox', { name: 'Knots' }), 'corner');
  await set(demo.getByRole('slider', { name: /^Place/ }), '60');
  await expect(read('pull')).toHaveText('1');
  await set(demo.getByRole('combobox', { name: 'Knots' }), 'even');
  await set(demo.getByRole('slider', { name: /^Place/ }), '0');
  await expect(read('pull')).toHaveText('3');
});

test('b-spline-sheet: a point moves its surroundings, or everything with Bézier', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-spline', 'b-spline-sheet');
  await expect(read('pieces')).toHaveText('25');
  const share = number(await read('share').textContent());
  expect(share).toBeLessThan(50);
  await demo.getByRole('button', { name: 'Degree 1' }).click();
  await expect(read('pieces')).toHaveText('49');
  await expect(read('most')).toHaveText('100 %');
  await demo.getByRole('button', { name: 'Bézier' }).click();
  await expect(read('pieces')).toHaveText('1');
  await expect(read('share')).toHaveText('100 % of the sheet');
});

test('b-spline-sheet: a heavy point pulls more, and a drag moves it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-spline', 'b-spline-sheet');
  const before = number(await read('most').textContent());
  await set(demo.getByRole('slider', { name: /^Its weight/ }), '8');
  expect(number(await read('most').textContent())).toBeGreaterThan(before + 20);
  const height = demo.getByRole('slider', { name: /^Its height/ });
  await set(demo.getByRole('combobox', { name: 'Net' }), 'flat');
  await expect(height).toHaveValue('0');
  const picture = await snapshot(demo);
  // The point next to the middle of the canvas is under the pointer or close to it.
  const box = (await demo.locator('canvas').boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 + 24);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2 - 60, { steps: 4 });
  await page.mouse.up();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(picture);
});

test('b-spline-round: only one weight is round', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-spline', 'b-spline-round');
  for (const shape of ['Ball', 'Ring', 'Vase']) {
    await demo.getByRole('button', { name: shape }).click();
    await demo.getByRole('button', { name: 'Set to 1/√2' }).click();
    await expect(read('out')).toHaveText('0 %');
    await expect(read('in')).toHaveText('0 %');
    await demo.getByRole('button', { name: 'Set to 1', exact: true }).click();
    expect(number(await read('out').textContent())).toBeGreaterThan(2);
    await expect(demo).toContainText('bulges');
    await set(demo.getByRole('slider', { name: /^Weight/ }), '0.3');
    expect(number(await read('in').textContent())).toBeGreaterThan(2);
    await expect(demo).toContainText('too flat');
  }
});
