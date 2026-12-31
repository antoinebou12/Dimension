import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ motors: 'motors', 'motors-machine': 'motors' });

test('motors: a servo holds the arm, and a weak one drops it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'motors');
  const angle = async () => number(await read('angle').textContent());
  await set(demo.getByLabel('Largest torque'), '120');
  await set(demo.getByLabel('Stiffness'), '12');
  await expect.poll(angle, { timeout: 15_000 }).toBeGreaterThan(40);
  await set(demo.getByLabel('Largest torque'), '10');
  await expect.poll(angle, { timeout: 15_000 }).toBeLessThan(-30);
});

test('motors-machine: gears and a doubled rope keep their ratio', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'motors', 'motors-machine');
  const value = async (name: string) => number(await read(name).textContent());
  await expect.poll(() => value('motor')).toBe(3);
  expect(await value('first')).toBeCloseTo(-1.2, 1);
  expect(await value('second')).toBeCloseTo(2.4, 1);
  await demo.getByRole('button', { name: 'Rail' }).click();
  await expect.poll(() => value('first'), { timeout: 15_000 }).toBeGreaterThan(2);
});
