import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'thick-fluids': 'thick-fluids', 'thick-fluids-lava': 'thick-fluids', terrain: 'terrain' });

test('thick-fluids: water wins the race, and toothpaste comes last', async ({ page }) => {
  const { read } = await openDemo(page, 'thick-fluids');
  const way = async (id: string) => number(await read(id).textContent());
  await expect.poll(() => way('water'), { timeout: 60_000 }).toBeGreaterThan(240);
  await expect.poll(() => way('ketchup'), { timeout: 60_000 }).toBeGreaterThan(60);
  expect(await way('toothpaste')).toBeLessThan(await way('ketchup'));
});

test('thick-fluids-lava: it gets cold and thick, but not without cooling', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'thick-fluids', 'thick-fluids-lava');
  const cold = async () => number(await read('cold').textContent());
  await expect.poll(cold, { timeout: 60_000 }).toBeLessThan(1100);
  expect(number(await read('thick').textContent())).toBeGreaterThan(500);
  await set(demo.getByRole('slider', { name: /^Cooling/ }), '0');
  await demo.getByRole('button', { name: 'Erupt again' }).click();
  await expect.poll(cold).toBe(1200);
});

test('terrain: only the triangles below a body are checked', async ({ page }) => {
  const { read } = await openDemo(page, 'terrain');
  await expect(read('all')).toHaveText('2560');
  await expect.poll(async () => number(await read('contacts').textContent()), { timeout: 60_000 }).toBeGreaterThan(8);
  const checked = number(await read('checked').textContent());
  expect(checked).toBeGreaterThan(0);
  expect(checked).toBeLessThan(80);
});
