import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ 'wind-tunnel': 'wind-tunnel', 'wind-tunnel-steps': 'wind-tunnel' });

test('wind-tunnel: a plate has more drag than a drop, and a wing has lift', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'wind-tunnel');
  const value = async (name: string) => number((await read(name).textContent())!.replace('−', '-'));
  const drag = async (shape: string) => {
    await demo.getByRole('button', { name: shape, exact: true }).click();
    // The first push of the wind is far larger. So wait, and take the mean of the next while.
    return demo.evaluate(async (root) => {
      const seen: number[] = [];
      for (let wind = 0; wind < 20; wind = Number(root.dataset.wind)) {
        if (wind >= 10) seen.push(Number(root.querySelector('[data-value="drag"]')!.textContent));
        await new Promise((next) => requestAnimationFrame(next));
      }
      return seen.reduce((sum, drag) => sum + drag, 0) / seen.length;
    });
  };
  const [plate, drop] = [await drag('Plate'), await drag('Drop')];
  expect(plate).toBeGreaterThan(1.20 * drop);
  await demo.getByRole('button', { name: 'Wing' }).click();
  await expect.poll(() => value('lift'), { timeout: 30_000 }).toBeGreaterThan(0.2);
  await set(demo.getByRole('slider', { name: 'Turn' }), '-12');
  await expect.poll(() => value('lift'), { timeout: 30_000 }).toBeLessThan(-0.1);
});

test('wind-tunnel: a shape that you draw stands in the wind', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wind-tunnel');
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const at = (x: number, y: number) => [box.x + x * box.width, box.y + y * box.height] as const;
  await page.mouse.move(...at(0.5, 0.35));
  await page.mouse.down();
  for (const [x, y] of [[0.52, 0.35], [0.53, 0.5], [0.52, 0.65], [0.5, 0.65], [0.49, 0.5], [0.495, 0.4]]) await page.mouse.move(...at(x, y), { steps: 6 });
  await page.mouse.up();
  await expect.poll(async () => number(await read('drag').textContent()), { timeout: 30_000 }).toBeGreaterThan(0.8);
  // Only rods have been measured.
  await expect(read('known')).toHaveText('–');
});

test('wind-tunnel-steps: the pressure removes all errors', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wind-tunnel', 'wind-tunnel-steps');
  const part = demo.getByRole('slider', { name: 'Part' });
  await set(part, '3');
  expect(number(await read('excess').textContent())).toBeGreaterThan(0.01);
  await set(part, '5');
  await expect(read('excess')).toHaveText('0');
});
