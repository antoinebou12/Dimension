import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({ lettering: 'lettering', 'lettering-distance': 'lettering', 'lettering-atlas': 'lettering' });

test('lettering: your text gets as large as you want, with gray pixels only at its edges', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lettering');
  const size = async () => (await read('picture').textContent())!.match(/\d+/g)!.map(Number);
  await demo.getByRole('textbox', { name: 'Text' }).fill('L');
  await set(demo.getByLabel('Height of a capital letter'), '14');
  // Twice as large as the drawing, which has 11 rows for a line and one stroke for an L.
  expect((await size())[1]).toBe(22);
  await expect(read('strokes')).toHaveText('1');
  expect(number(await read('gray').textContent())).toBeGreaterThan(0);
  await demo.getByLabel('Gray edges').uncheck();
  await expect(read('gray')).toHaveText('0');
  await demo.getByRole('textbox', { name: 'Text' }).fill('L=');
  await expect(read('strokes')).toHaveText('3');
  await demo.getByRole('textbox', { name: 'Text' }).fill('');
  await drawn(page);
  await expect(read('strokes')).toHaveText('0');
});

test('lettering-distance: the pointer finds ink on the path and none far away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lettering', 'lettering-distance');
  await demo.getByRole('button', { name: '8', exact: true }).click();
  await expect(read('ink')).toHaveText('no');
  const box = (await demo.locator('canvas').boundingBox())!;
  // The 8 stands on 0 and is 7 high, in a picture from −3.4 to 9.6. Its middle point is at 3.8.
  await demo.locator('canvas').hover({ position: { x: box.width / 2, y: (box.height * (9.6 - 3.8)) / 13 } });
  await expect(read('ink')).toHaveText('yes');
  expect(number(await read('distance').textContent())).toBeLessThan(0.1);
  const before = await snapshot(demo);
  await demo.getByLabel('Points of the drawing').uncheck();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
});

test('lettering-atlas: stored distances give a much better letter than stored ink', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lettering', 'lettering-atlas');
  const wrong = async (side: string) => number(await read(side).textContent());
  for (const pixels of ['7', '10', '20']) {
    await set(demo.getByLabel('Pixels for a capital letter'), pixels);
    expect(await wrong('distance')).toBeLessThan(0.5 * (await wrong('ink')));
  }
  expect(await wrong('distance')).toBeLessThan(3);
  // Another letter from the atlas has another width.
  const before = await read('size').textContent();
  const atlas = demo.locator('canvas').last();
  await atlas.scrollIntoViewIfNeeded();
  await atlas.click({ position: { x: 12, y: 12 } });
  await drawn(page);
  expect(await read('size').textContent()).not.toBe(before);
});
