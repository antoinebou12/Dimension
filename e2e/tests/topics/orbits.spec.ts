import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({ orbits: 'orbits', 'orbits-transfer': 'orbits', 'orbits-three': 'orbits' });

test('orbits: pieces of equal time have equal areas, and a fast planet leaves', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'orbits');
  for (const name of ['Earth', 'Stretched', 'Too fast']) {
    await demo.getByRole('button', { name }).click();
    await drawn(page);
    const [small, large] = (await read('pieces').textContent())!.match(/[\d.]+/g)!.map(Number);
    expect(small).toBeGreaterThan(0.1);
    expect(large / small).toBeLessThan(1.002);
  }
  await expect(read('year')).toHaveText('never');
  await demo.getByRole('button', { name: 'Earth' }).click();
  await drawn(page);
  await expect(read('year')).toHaveText(/^(1 years|365 days)$/);
  expect(Math.abs(number(await read('speed').textContent()) - 29.8)).toBeLessThan(0.1);
});

test('orbits-transfer: on the best day, the ship meets its planet', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'orbits', 'orbits-transfer');
  await expect(read('time')).toHaveText('259 days');
  expect(number(await read('miss').textContent())).toBeGreaterThan(50);
  for (const name of ['Mars', 'Venus', 'Jupiter']) {
    await demo.getByRole('button', { name }).click();
    await demo.getByRole('button', { name: 'Best day' }).click();
    await drawn(page);
    expect(number(await read('miss').textContent()), name).toBeLessThan(5);
  }
});

test('orbits-three: the triangle is chaos, and the eight is not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'orbits', 'orbits-three');
  const end = async (name: string) => {
    await demo.getByRole('button', { name }).click();
    const picture = demo.getByRole('slider', { name: /^Picture/ });
    await set(picture, (await picture.getAttribute('max'))!);
    return Number((await read('now').textContent())!.replace('−', '-'));
  };
  expect(await end('Triangle 3, 4, 5')).toBeGreaterThan(1);
  expect(await end('Figure eight')).toBeLessThan(1e-3);
});
