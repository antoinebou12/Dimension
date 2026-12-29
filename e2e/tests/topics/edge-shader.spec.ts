import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo } from '../pages';

demos({ 'edge-shader': 'edge-shader' });

test('edge-shader: cube isolates depth silhouettes and interior normal creases', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'edge-shader');
  await demo.getByRole('button', { name: 'Cube (creases)' }).click();
  await drawn(page);
  expect(number(await read('depth').textContent())).toBeGreaterThan(100);
  expect(number(await read('normal').textContent())).toBeGreaterThan(50);

  await demo.getByRole('button', { name: 'Depth only' }).click();
  await drawn(page);
  expect(number(await read('normal').textContent())).toBe(0);

  await demo.getByRole('button', { name: 'Normal only' }).click();
  await drawn(page);
  expect(number(await read('depth').textContent())).toBe(0);
});
