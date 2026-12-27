import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ dem: 'dem', 'dem-contact': 'dem' });

test('dem: a small hole gets blocked, shaking helps, and without friction it flows', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'dem');
  const passed = async () => number(await read('passed').textContent());
  await expect(read('state')).toHaveText('Blocked', { timeout: 30_000 });
  await expect(read('flow')).toHaveText('0');
  const before = await passed();
  await expect
    .poll(async () => {
      await demo.getByRole('button', { name: 'Shake' }).click();
      return passed();
    }, { timeout: 30_000 })
    .toBeGreaterThan(before);
  await set(demo.getByLabel('Opening'), '5');
  await set(demo.getByLabel('Friction'), '0');
  await expect.poll(async () => number(await read('flow').textContent()), { timeout: 30_000 }).toBeGreaterThan(150);
  await expect(read('state')).toHaveText('Flows');
});

test('dem-contact: the force grows faster than the overlap, and friction has a limit', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'dem', 'dem-contact');
  const slider = (name: string) => demo.getByRole('slider', { name });
  const force = async (name: string) => number(await read(name).textContent());
  await demo.getByRole('button', { name: 'Take apart' }).click();
  await set(slider('Overlap'), '1');
  const one = await force('normal');
  await set(slider('Overlap'), '2');
  expect((await force('normal')) / one).toBeCloseTo(2 ** 1.5, 1);

  await set(slider('Overlap'), '1');
  await set(slider('Shift'), '0.2');
  await expect(read('state')).toHaveText('Sticks');
  expect(await force('sideways')).toBeLessThan(await force('limit'));
  await set(slider('Shift'), '1');
  await expect(read('state')).toHaveText('Slips');
  expect(await force('sideways')).toBe(await force('limit'));
  // On the way back it sticks at once.
  await set(slider('Shift'), '0.9');
  await expect(read('state')).toHaveText('Sticks');
  await set(slider('Overlap'), '0');
  await expect(read('state')).toHaveText('Open');
  await expect(read('normal')).toHaveText('0 N');
});
