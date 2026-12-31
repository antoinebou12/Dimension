import { test, expect } from '@playwright/test';
import { demos, number, openDemo, snapshot } from '../pages';

demos({
  'sdf-modeling': 'sdf-modeling',
});

const whole = (text: string | null) => number((text ?? '').replace(/[^\d.]/g, ''));

test('sdf-modeling: each example draws, gives triangles, and can be cut open', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sdf-modeling');
  const triangles = () => read('triangles').textContent().then(whole);
  let last = '';
  const examples = demo.getByRole('group', { name: 'Example' }).getByRole('button');
  for (let i = (await examples.count()) - 1; i >= 0; i--) {
    await examples.nth(i).click();
    await expect.poll(() => snapshot(demo)).not.toBe(last);
    await expect.poll(triangles).toBeGreaterThan(200);
    last = await snapshot(demo);
  }
  await demo.getByLabel('Cut open').check();
  await expect.poll(() => snapshot(demo)).not.toBe(last);
});
