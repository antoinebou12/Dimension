import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ 'surface-maps': 'parallax-maps', 'pom-diagram': 'parallax-maps' });

test('surface-maps: each shading mode renders differently on the flat quad', async ({ page }) => {
  const { demo } = await openDemo(page, 'parallax-maps', 'surface-maps');
  const pics = new Set<string>();
  for (const name of ['Flat diffuse', '+ Normal', '+ Rough & ORM', 'Simple parallax', 'POM', 'POM + shadow']) {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    pics.add(await snapshot(demo));
  }
  expect(pics.size).toBe(6);
});

test('pom-diagram: grazing view shifts the hit point along the height field', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'parallax-maps', 'pom-diagram');
  await set(demo.getByLabel('View angle'), '0');
  expect(number(await read('uhit').textContent())).toBeCloseTo(0.62, 2);
  await set(demo.getByLabel('View angle'), '48');
  expect(number(await read('uhit').textContent())).toBeLessThan(0.62);
  expect(number(await read('err').textContent())).toBeLessThan(0.08);
});
