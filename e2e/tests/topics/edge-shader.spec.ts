import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ 'edge-shader': 'edge-shader', 'edge-shader-column': 'edge-shader', 'edge-shader-photo': 'edge-shader' });

// Without a graphics card, the turning picture leaves no time for the tests.
test.beforeEach(({ page }) => page.emulateMedia({ reducedMotion: 'reduce' }));

test('edge-shader: the graphics card finds the same lines as Rust, and each buffer adds some', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'edge-shader');
  const compare = demo.getByRole('button', { name: 'Compare with the Rust code' });
  for (const operator of ['sobel', 'roberts']) {
    await demo.getByLabel('Compare with', { exact: true }).selectOption(operator);
    await compare.click();
    await drawn(page);
    expect(number(await read('wrong').textContent())).toBeLessThan(0.5);
    const inked = number(await read('inked').textContent());
    expect(inked).toBeGreaterThan(1);
    expect(inked).toBeLessThan(40);
  }
});

test('edge-shader-column: flat surfaces lose their lines, jumps keep them', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'edge-shader', 'edge-shader-column');
  await set(demo.getByLabel('Height of the eye'), '0.4');
  expect(number(await read('floor').textContent())).toBeGreaterThan(0);
  await demo.getByLabel('Forgive flat surfaces').check();
  expect(number(await read('floor').textContent())).toBe(0);
  expect(number(await read('lines').textContent())).toBeGreaterThan(0);
});
