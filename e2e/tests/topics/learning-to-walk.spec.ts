import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({
  'learning-to-walk': 'learning-to-walk',
  'learning-to-walk-inside': 'learning-to-walk',
  'learning-to-walk-cut': 'learning-to-walk',
});

test('learning-to-walk: slopes teach the creature to walk', async ({ page }) => {
  test.setTimeout(120_000);
  const { demo, read } = await openDemo(page, 'learning-to-walk');
  await set(demo.getByRole('slider', { name: /^Time to learn for/ }), '1');
  const lessons = () => read('lessons').textContent().then(number);
  await expect.poll(lessons, { timeout: 90_000 }).toBeGreaterThan(60);
  const [best, luck] = [number(await read('best').textContent()), number(await read('luck').textContent())];
  expect(best).toBeGreaterThan(1.8);
  expect(luck).toBeGreaterThan(0.2);
  expect(best).toBeGreaterThan(luck);
});

test('learning-to-walk-inside: the pieces change the memory and not the slope', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'learning-to-walk', 'learning-to-walk-inside');
  const caption = demo.locator('.caption');
  const piece = demo.getByRole('slider', { name: /^Steps in one piece/ });
  const slopes: string[] = [];
  for (const [steps, unit] of [['50', /MB$/], ['10', /kB$/]] as const) {
    await set(piece, steps);
    // The caption of the last run can still be there, but its memory has another unit.
    await expect(read('tape')).toHaveText(unit, { timeout: 20_000 });
    await expect(caption).toContainText('The start is reached', { timeout: 20_000 });
    slopes.push((await read('slope').textContent())!);
  }
  expect(slopes[0]).toBe(slopes[1]);
  expect(number(slopes[0])).toBeCloseTo(4, 0);
});

test('learning-to-walk-cut: a long run has a wild hill', async ({ page }) => {
  test.setTimeout(90_000);
  const { demo, read } = await openDemo(page, 'learning-to-walk', 'learning-to-walk-cut');
  const tops = async () => {
    await expect(read('bends')).not.toHaveText('–', { timeout: 60_000 });
    return number(await read('bends').textContent());
  };
  expect(await tops()).toBeLessThan(6);
  await set(demo.getByRole('slider', { name: /^Time of the run/ }), '6');
  expect(await tops()).toBeGreaterThan(15);
  await expect(read('whole')).toHaveText(/^\d+,\d{3} m$/); // More than 1000 m.
});
