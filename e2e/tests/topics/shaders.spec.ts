import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  shaders: 'shaders', 'shaders-curves': 'shaders', 'shaders-group': 'shaders',
  'shader-patterns': 'shader-patterns', 'shader-warp': 'shader-patterns',
});

test('shaders: each example paints its own picture', async ({ page }) => {
  const { demo } = await openDemo(page, 'shaders');
  await demo.getByRole('button', { name: 'Stop the time' }).click();
  const pictures = new Set<string>();
  const names = ['Sun', 'Place as color', 'A curve', 'Distances', 'Flower', 'Turning', 'Tiles', 'Chance', 'Cells', 'Clouds',
    'Domain warp', 'Ridged noise', 'Caustics', 'Voronoi edges'];
  for (const name of names) {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    pictures.add(await snapshot(demo));
    expect(await demo.getAttribute('data-problem')).toBeNull();
  }
  expect(pictures.size).toBe(names.length);
});

test('shaders: a changed text gives a new picture, and a mistake gives its line', async ({ page }) => {
  const { demo } = await openDemo(page, 'shaders');
  const text = demo.getByRole('textbox');
  await text.fill('void main() {\n  gl_FragColor = vec4(1.0, 0.0, 0.0, 1.0);\n}');
  await drawn(page);
  const red = await snapshot(demo);
  await text.fill('void main() {\n  gl_FragColor = vec4(0.0, 0.0, 1.0, 1.0);\n}');
  await drawn(page);
  const blue = await snapshot(demo);
  expect(blue).not.toBe(red);
  await text.fill('void main() {\n  gl_FragColor = vec4(0.0, 0.0, 1.0);\n}');
  await expect(demo).toHaveAttribute('data-problem', 'yes');
  await expect(demo.locator('.caption')).toContainText('Line 2');
});

test('shaders-curves: a formula of your own gets a curve', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shaders', 'shaders-curves');
  await demo.getByRole('textbox').fill('a * x + b');
  await set(demo.getByRole('slider', { name: /^a\b/ }), '0.5');
  await set(demo.getByRole('slider', { name: /^b\b/ }), '0.25');
  expect(number(await read('at0').textContent())).toBeCloseTo(0.25, 2);
  expect(number(await read('at1').textContent())).toBeCloseTo(0.75, 2);
  await demo.getByRole('textbox').fill('a * ');
  await expect(demo).toHaveAttribute('data-problem', 'yes');
});

test('shader-patterns: every line folds the place of the marked pixel', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shader-patterns');
  const line = demo.getByRole('slider', { name: /^Line/ });
  await set(line, '0');
  expect(await read('to').textContent()).toBe(await read('from').textContent());
  const whole = await snapshot(demo);
  await set(line, '2');
  expect(await snapshot(demo)).not.toBe(whole);
  // After the last line, every pixel looks into the stamp.
  for (const name of ['Tiles', 'Bricks', 'Mirrors', 'Turned tiles', 'Twist', 'Waves']) {
    await demo.getByRole('button', { name, exact: true }).click();
    await set(line, (await line.getAttribute('max'))!);
    const [x, y] = (await read('to').textContent())!.split(', ').map(number);
    expect(Math.max(Math.abs(x), Math.abs(y)), name).toBeLessThanOrEqual(0.5);
  }
});

test('shader-warp: clouds that push clouds cost more and look different', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'shader-patterns', 'shader-warp');
  const work: number[] = [];
  const pictures = new Set<string>();
  for (const name of ['Plain clouds', 'Pushed once', 'Pushed twice']) {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    work.push(number(await read('work').textContent()));
    pictures.add(await snapshot(demo));
  }
  expect(work[0]).toBeLessThan(work[1]);
  expect(work[1]).toBeLessThan(work[2]);
  expect(pictures.size).toBe(3);
});
