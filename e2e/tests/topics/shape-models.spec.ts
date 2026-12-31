import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({
  'sdf-modeling': 'sdf-modeling',
  'mesh-generation': 'mesh-generation',
  'mesh-codes': 'mesh-generation',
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

test('mesh-generation: a word becomes a shape that looks like it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mesh-generation');
  const step = demo.getByLabel(/^Step of the flow/);
  for (const name of ['Ball', 'Box', 'Can', 'Ring', 'Chair']) {
    await demo.getByRole('button', { name, exact: true }).click();
    await set(step, '16');
    await expect(read('like')).toHaveText(name);
    expect(whole(await read('triangles').textContent())).toBeGreaterThan(200);
  }
});

test('mesh-codes: two numbers morph the shape, and the network can learn again', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'mesh-generation', 'mesh-codes');
  const shape = demo.locator('canvas').nth(1);
  const picture = () => shape.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const before = await picture();
  await set(demo.getByLabel('First number'), '0.4');
  expect(await picture()).not.toBe(before);
  expect(whole(await read('size').textContent())).toBeGreaterThan(5000);

  await demo.getByRole('button', { name: 'Learn from zero' }).click();
  const lesson = () => demo.locator('.caption').textContent().then((text) => whole((/Lesson ([\d\s]+) of/.exec(text ?? '') ?? [])[1] ?? '0'));
  await expect.poll(lesson, { timeout: 20_000 }).toBeGreaterThan(100);
  await demo.getByRole('button', { name: 'Stop' }).click();
});
