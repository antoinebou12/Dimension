import { test, expect } from '@playwright/test';

test('ICP brings the two scans together, step by step', async ({ page }) => {
  const problems: string[] = [];
  page.on('pageerror', (e) => problems.push(e.message));
  await page.goto('/pointsetregistration/');
  const demo = page.locator('#icp');
  await expect(demo).toHaveAttribute('data-state', 'ready', { timeout: 30_000 });
  const error = async () => Number.parseFloat((await demo.locator('[data-value="error"]').textContent())!);

  const step = demo.getByRole('slider', { name: 'Step' });
  for (const shape of ['Rabbit', 'Wave']) {
    await demo.getByRole('button', { name: shape }).click();
    await step.fill('1');
    // The numbers follow with the next picture.
    await expect.poll(error).toBeGreaterThan(0);
    const start = await error();
    await step.fill((await step.getAttribute('max'))!);
    await expect.poll(error, { message: shape }).toBeLessThan(start / 3);
  }
  expect(problems).toEqual([]);
});
