import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ buoyancy: 'buoyancy' });

test('buoyancy: a body sinks in as far as its density says', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'buoyancy');
  const below = async () => number(await read('below').textContent());
  await demo.getByRole('button', { name: 'Raft' }).click();
  for (const density of [300, 700]) {
    await set(demo.getByLabel('Density of the body'), String(density));
    await expect(read('share')).toHaveText(`${density / 10} %`);
    await expect.poll(async () => Math.abs((await below()) - density / 10), { timeout: 20_000 }).toBeLessThan(3);
  }
  await set(demo.getByLabel('Density of the body'), '1300');
  await expect.poll(below, { timeout: 20_000 }).toBeGreaterThan(98);
});
