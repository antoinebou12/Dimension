import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'nelder-mead': 'nelder-mead', 'nelder-mead-moves': 'nelder-mead', 'nelder-mead-trap': 'nelder-mead' });

test('nelder-mead: the triangle ends at the lowest point', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'nelder-mead');
  for (const land of ['Banana valley', "Rosenbrock's valley", 'Hills and dips', 'Four valleys']) {
    await demo.getByRole('button', { name: land }).click();
    const before = number(await read('size').textContent());
    await demo.getByRole('slider', { name: 'Step' }).press('End');
    await expect(demo).toContainText('Arrived');
    expect(number(await read('size').textContent())).toBeLessThan(before / 1e6);
    expect(number(await read('far').textContent())).toBeLessThan(1e-4);
  }
});

test('nelder-mead-moves: the height of the mirrored corner decides', async ({ page }) => {
  const { demo } = await openDemo(page, 'nelder-mead', 'nelder-mead-moves');
  const height = demo.getByLabel('Height at the mirrored corner');
  for (const [value, text] of [['1', 'go twice as far'], ['3', 'good enough'], ['7', 'half of the way'], ['9', 'a place inside']]) {
    await set(height, value);
    await expect(demo).toContainText(text);
  }
});

test('nelder-mead-trap: the triangle stops half a unit away, and a fresh one arrives', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'nelder-mead', 'nelder-mead-trap');
  await demo.getByRole('slider', { name: 'Step' }).press('End');
  await expect(read('far')).toContainText('0.5');
  await expect(demo).toContainText('still goes down here');
  await demo.getByRole('button', { name: 'fresh triangle' }).click();
  await demo.getByRole('slider', { name: 'Step' }).press('End');
  await expect(demo).toContainText('Arrived');
});
