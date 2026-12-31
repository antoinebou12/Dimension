import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'convex-pieces-drop': 'convex-pieces',
  'convex-pieces': 'convex-pieces',
  'convex-pieces-cut': 'convex-pieces',
  'convex-pieces-count': 'convex-pieces',
});

test('balls fall into the mug of pieces and not into the mug with one hull', async ({ page }) => {
  const { read } = await openDemo(page, 'convex-pieces', 'convex-pieces-drop');
  const inside = read('inside');
  await expect.poll(async () => number(await inside.last().textContent()), { timeout: 30_000 }).toBeGreaterThan(8);
  await expect(inside.first()).toHaveText('0 of 24');
});

test('a corner becomes two exact boxes, and a mug gets closer to its solid', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'convex-pieces');
  const step = demo.getByRole('slider', { name: 'Step' });
  const last = async () => set(step, (await step.getAttribute('max'))!);

  await demo.getByRole('button', { name: 'Corner' }).click();
  await last();
  await expect(read('pieces')).toHaveText('2');
  await expect(read('extra')).toHaveText('0.0 %');
  await expect(read('air')).toHaveText('0.0 %');

  await demo.getByRole('button', { name: 'Mug' }).click();
  await set(step, '0');
  const whole = number(await read('extra').textContent());
  await expect(demo.locator('.caption')).toContainText('One hull');
  // It computes a little in each frame, and joining comes last.
  await expect.poll(async () => {
    await last();
    return demo.locator('.caption').textContent();
  }, { timeout: 30_000 }).toContain('Two pieces become one');
  await expect.poll(async () => {
    await last();
    return number(await read('pieces').textContent());
  }).toBe(12);
  expect(number(await read('extra').textContent())).toBeLessThan(0.3 * whole);
});

test('no plane costs less than the best cut', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'convex-pieces', 'convex-pieces-cut');
  await expect(read('extra')).toHaveText('0.0 %');
  const least = number(await read('least').textContent());
  const place = demo.getByRole('slider', { name: 'Place' });
  for (const axis of ['0', '1', '2']) {
    await set(demo.getByLabel('Cut across'), axis);
    for (const at of ['2', '9']) {
      await set(place, at);
      expect(number(await read('cost').textContent())).toBeGreaterThanOrEqual(least);
    }
  }
});

test('many pieces follow the duck more closely than few', async ({ page }) => {
  const { read } = await openDemo(page, 'convex-pieces', 'convex-pieces-count');
  await expect(read('extra').last()).toHaveText(/%/, { timeout: 30_000 });
  const [few, many] = await read('extra').allTextContents();
  expect(number(many)).toBeLessThan(number(few));
});
