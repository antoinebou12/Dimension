import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ mpm: 'mpm', 'mpm-3d': 'mpm', 'mpm-drop': 'mpm', 'mpm-step': 'mpm', 'mpm-law': 'mpm' });

test('mpm: every scene has particles, and stiffer materials need more steps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mpm');
  for (const name of ['Side by side', 'Snowball', 'Swim']) {
    await demo.getByRole('button', { name, exact: true }).click();
    await drawn(page);
    expect(number((await read('count').textContent())!.replace(',', '')), name).toBeGreaterThan(200);
  }
  const stiffness = demo.getByRole('slider', { name: /^Stiffness/ });
  await set(stiffness, '-2');
  const soft = number(await read('steps').textContent());
  await set(stiffness, '1');
  await expect.poll(async () => number(await read('steps').textContent())).toBeGreaterThan(2 * soft);
});

test('mpm: poured sand gets more and more', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mpm');
  await demo.getByRole('button', { name: 'Pour sand' }).click();
  await expect.poll(async () => number(await read('count').textContent())).toBeGreaterThan(30);
});

test('mpm-step: the grid gets all the mass of the particles', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mpm', 'mpm-step');
  const part = demo.getByRole('slider', { name: /^Part/ });
  await set(part, '0');
  await expect(read('nodes')).toHaveText('empty');
  const before = await snapshot(demo);
  const mass = await read('mass').textContent();
  for (const step of ['1', '2', '13']) {
    await set(part, step);
    expect(await read('nodes').textContent()).toBe(mass);
  }
  expect(await snapshot(demo)).not.toBe(before);
  // Going back computes everything from the start and gives the same picture.
  await set(part, '0');
  expect(await snapshot(demo)).toBe(before);
});

test('mpm-law: jelly remembers its size, and snow forgets it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mpm', 'mpm-law');
  const width = demo.getByRole('slider', { name: /^Width/ });
  const pressed = async (name: string) => {
    await demo.getByRole('button', { name, exact: true }).click();
    await set(width, '0.85');
    return { rest: number(await read('rest').textContent()), stress: number(await read('stress').textContent()) };
  };
  // The first change of the slider stops the movement.
  await set(width, '1');
  const [jelly, snow, water] = [await pressed('Jelly'), await pressed('Snow'), await pressed('Water')];
  expect(jelly.rest).toBeCloseTo(100, 0);
  expect(snow.rest).toBeLessThan(90);
  expect(jelly.stress).toBeLessThan(0);
  expect(water.stress).toBeLessThan(0);
  await set(width, '1.1');
  expect(number(await read('stress').textContent())).toBeCloseTo(0, 1);
});

test('mpm-3d: more water makes the tank fuller, and without gravity the momentum stays', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'mpm', 'mpm-3d');
  const value = async (name: string) => number((await read(name).textContent())!.replaceAll(',', ''));
  await expect.poll(() => value('count')).toBeGreaterThan(5000);
  const [count, mass] = [await value('count'), await value('mass')];
  await demo.getByLabel('Drop', { exact: true }).selectOption('water');
  await demo.getByRole('button', { name: 'Drop it now' }).click();
  await expect.poll(() => value('count')).toBeGreaterThan(count + 100);
  await expect.poll(() => value('mass')).toBeGreaterThan(mass);
  expect(await value('volume')).toBeGreaterThan(90);

  await demo.getByRole('button', { name: 'No gravity' }).click();
  await expect.poll(() => value('count')).toBeLessThan(count);
  const momentum = await value('momentum');
  expect(momentum).toBeGreaterThan(2);
  await page.waitForTimeout(600);
  expect(Math.abs((await value('momentum')) / momentum - 1)).toBeLessThan(0.02);
});

test('mpm-drop: snow stays smaller where the ball pressed it, water keeps its volume', async ({ page }) => {
  test.slow();
  const { read } = await openDemo(page, 'mpm', 'mpm-drop');
  const value = async (name: string) => number(await read(name).textContent());
  await expect.poll(() => value('snow'), { timeout: 60_000 }).toBeLessThan(92);
  for (const name of ['jelly', 'sand', 'water']) expect(await value(name), name).toBeGreaterThan(94);
});
