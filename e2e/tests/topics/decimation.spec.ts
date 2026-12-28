import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ decimation: 'decimation' });

test('decimation: lowering target triangles simplifies mesh and increases QEM error', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'decimation');
  const full = await snapshot(demo);
  await set(demo.getByLabel(/Keep triangles/), '100');
  await drawn(page);
  const fullTris = number((await read('tris').textContent())!.split('/')[0]);
  const fullErr = number(await read('err').textContent());

  await set(demo.getByLabel(/Keep triangles/), '30');
  await drawn(page);
  const lowTris = number((await read('tris').textContent())!.split('/')[0]);
  const lowErr = number(await read('err').textContent());
  expect(lowTris).toBeLessThan(fullTris);
  expect(lowErr).toBeGreaterThanOrEqual(fullErr);
  expect(await snapshot(demo)).not.toBe(full);
});
