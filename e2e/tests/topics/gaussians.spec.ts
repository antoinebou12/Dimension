import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  gaussian: 'gaussian',
  'gaussian-board': 'gaussian',
  'gaussian-hill': 'gaussian',
  'gaussian-pair': 'gaussian',
  'gaussian-splatting': 'gaussian-splatting',
  'gaussian-splatting-project': 'gaussian-splatting',
  'gaussian-splatting-order': 'gaussian-splatting',
  'gaussian-splatting-fit': 'gaussian-splatting',
});

const press = async (demo: Locator, name: string) => {
  await demo.getByRole('button', { name, exact: true }).click();
  await drawn(demo.page());
};

/** Moves the pointer over a canvas, with places in parts of its width and height. */
async function drag(canvas: Locator, from: readonly [number, number], to: readonly [number, number]) {
  const box = (await canvas.boundingBox())!;
  const { mouse } = canvas.page();
  const move = ([x, y]: readonly [number, number]) => mouse.move(box.x + x * box.width, box.y + y * box.height);
  await move(from);
  await mouse.down();
  await move(to);
  await mouse.up();
  await drawn(canvas.page());
}

test('gaussian: a narrow bell is higher, and the shares stay the same', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian');
  await expect(read('top')).toHaveText('0.399');
  await expect(read('height')).toHaveText('0.130');
  await expect(read('below')).toHaveText('93.3%');
  await set(demo.getByLabel('Width σ'), '2');
  await expect(read('top')).toHaveText('0.199');
  await set(demo.getByLabel('Place x'), '2');
  // One width above the middle: a half and half of 68.3%.
  await expect(read('distance')).toHaveText('1.00 σ');
  await expect(read('below')).toHaveText('84.1%');
  await expect(read('formula')).toContainText('0.121');
});

test('gaussian: the middle can be dragged', async ({ page }) => {
  const { demo } = await openDemo(page, 'gaussian');
  const box = (await demo.locator('canvas').boundingBox())!;
  // The dot sits on the top of the bell, in the middle of the plot.
  const [x, y] = [(38 + box.width - 14) / 2 / box.width, (24 + (box.height - 128) * (1 - 0.399 / 0.72)) / box.height];
  await drag(demo.locator('canvas'), [x, y], [x + 0.2, y]);
  expect(Number(await demo.getByLabel('Middle μ').inputValue())).toBeGreaterThan(2);
});

test('gaussian-board: a thousand balls come close to the theory', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian', 'gaussian-board');
  await press(demo, 'Pause');
  await press(demo, '1000 at once');
  expect(number(await read('mean').textContent())).toBeCloseTo(6, 0);
  await expect(read('spread-theory')).toHaveText('1.73');
  expect(Math.abs(number(await read('spread').textContent()) - 1.73)).toBeLessThan(0.15);
  await set(demo.getByLabel('Chance to go right'), '0.9');
  await expect(read('mean-theory')).toHaveText('10.80');
});

test('gaussian-hill: without covariance, the ellipse stands straight', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian', 'gaussian-hill');
  await expect(read('angle')).toHaveText('31°');
  await expect(read('one')).toContainText('theory 39.3%');
  await set(demo.getByLabel('How x and y go together'), '0');
  await expect(read('angle')).toHaveText('0°');
  await expect(read('long')).toHaveText('1.60');
  await expect(read('short')).toHaveText('1.10');
  const before = await snapshot(demo);
  const map = demo.locator('canvas').first();
  const box = (await map.boundingBox())!;
  // The long axis ends 1.6 units to the right of the middle. Pull it up to 45 degrees.
  const unit = Math.min(box.width, box.height) / 8.8;
  const [right, up] = [unit / box.width, unit / box.height];
  await drag(map, [0.5 + 1.6 * right, 0.5], [0.5 + 1.2 * right, 0.5 - 1.2 * up]);
  expect(Math.abs(number(await read('angle').textContent()) - 45)).toBeLessThan(3);
  expect(await snapshot(demo)).not.toBe(before);
});

test('gaussian-pair: a product is sharper and a sum is wider than both', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian', 'gaussian-pair');
  await expect(read('middle')).toHaveText('3.47');
  await expect(read('width')).toHaveText('0.51');
  await press(demo, 'Add two random numbers');
  await expect(read('middle')).toHaveText('6.00');
  await expect(read('width')).toHaveText('1.17');
});

test('gaussian-splatting: the island turns, and its settings change the picture', async ({ page }) => {
  test.slow();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'gaussian-splatting');
  await expect(demo.getByLabel('Keep turning')).not.toBeChecked();
  expect(number(await read('count').textContent())).toBeGreaterThan(5000);
  const canvas = demo.locator('canvas');
  const { height } = (await canvas.boundingBox())!;
  /** While nothing moves, the picture gets all pixels, and then it does not change any more. */
  const still = async () => {
    const rows = async () => Number((await read('size').textContent())!.split('×')[1]);
    await expect.poll(rows).toBeGreaterThanOrEqual(Math.floor(height) - 3);
    await drawn(page);
    return snapshot(demo);
  };
  let last = await still();
  await page.waitForTimeout(400);
  expect(await snapshot(demo)).toBe(last);
  const changes = async () => {
    const next = await still();
    expect(next).not.toBe(last);
    last = next;
  };
  await drag(canvas, [0.5, 0.5], [0.6, 0.45]);
  await changes();
  await canvas.press('ArrowLeft');
  await changes();
  await set(demo.getByLabel('Size of the blobs'), '0.05');
  await changes();
  await press(demo, 'Solid ellipses');
  await changes();
  await set(demo.getByLabel('Size of the blobs'), '1');
  await changes();
  await demo.getByLabel('Sort by depth').uncheck();
  await changes();
  // The largest blobs from the nearest place are the slowest picture.
  await press(demo, 'Soft blobs');
  await set(demo.getByLabel('Distance'), '3');
  await set(demo.getByLabel('Size of the blobs'), '1.2');
  await changes();
});

test('gaussian-splatting-project: a ball becomes a circle, and distance makes it smaller', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian-splatting', 'gaussian-splatting-project');
  for (const name of ['a', 'b', 'c']) await set(demo.getByLabel(`Size ${name}`), '0.2');
  await set(demo.getByLabel('To the side'), '0');
  await set(demo.getByLabel('Distance'), '2');
  // The picture has 200 pixels per unit at the distance 1. So 0.2 at the distance 2 is 20 pixels long.
  await expect(read('long')).toHaveText('20.0 pixels');
  await expect(read('short')).toHaveText('20.0 pixels');
  await set(demo.getByLabel('Distance'), '4');
  await expect(read('long')).toHaveText('10.0 pixels');
  // A turn does not change a ball.
  await set(demo.getByLabel('Turn'), '90');
  await expect(read('turn')).toContainText('0.68');
  await expect(read('short')).toHaveText('10.0 pixels');
  expect(Math.abs(number(await read('inside').textContent()) - 86.5)).toBeLessThan(3);
});

test('gaussian-splatting-project: a large blob near the camera leaves its ellipse', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gaussian-splatting', 'gaussian-splatting-project');
  await set(demo.getByLabel('Size a'), '0.5');
  await set(demo.getByLabel('Tilt'), '0');
  await set(demo.getByLabel('Turn'), '75');
  await set(demo.getByLabel('Distance'), '1.5');
  expect(number(await read('inside').textContent())).toBeLessThan(83);
});

test('gaussian-splatting-order: without sorting, the picture is right from one side only', async ({ page }) => {
  const { demo } = await openDemo(page, 'gaussian-splatting', 'gaussian-splatting-order');
  const names = (table: string) => demo.locator(`[data-value="${table}"] tbody th`).allInnerTexts();
  const pictures = () => demo.locator('canvas').evaluateAll((all) => (all as HTMLCanvasElement[]).map((el) => el.toDataURL()));
  expect(await names('sorted')).toEqual(['Red', 'Yellow', 'Green', 'Blue']);
  expect(await names('unsorted')).toEqual(['Blue', 'Green', 'Yellow', 'Red']);
  const [left, right] = await pictures();
  expect(left).not.toBe(right);
  await set(demo.getByLabel('Walk around'), '180');
  expect(await names('sorted')).toEqual(['Blue', 'Green', 'Yellow', 'Red']);
  const [one, other] = await pictures();
  expect(one).toBe(other);
  // A click chooses the pixel. In the corner, there is no blob, so all of the light gets through.
  await demo.locator('canvas').first().click({ position: { x: 4, y: 4 } });
  await drawn(page);
  await expect(demo.locator('[data-value="unsorted"] tbody td:nth-child(3)')).toHaveText(Array(4).fill('100%'));
});

test('gaussian-splatting-fit: the blobs come close to the picture', async ({ page }) => {
  test.slow();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'gaussian-splatting', 'gaussian-splatting-fit');
  await expect(read('steps')).toHaveText('0 of 1500');
  await press(demo, 'One step');
  await expect(read('steps')).toHaveText('1 of 1500');
  const first = number(await read('error').textContent());
  expect(first).toBeGreaterThan(50);
  /** Learns until the end, and returns how far the picture is off. */
  const learn = async () => {
    await expect(read('steps')).toHaveText('1500 of 1500', { timeout: 60_000 });
    return number(await read('error').textContent());
  };
  await set(demo.getByLabel('Number of blobs'), '100');
  const grown = await learn();
  await expect(read('count')).toHaveText('100');
  await demo.getByLabel('Start with fewer and add more').uncheck();
  await drawn(page);
  const fixed = await learn();
  expect(fixed).toBeLessThan(0.25 * first);
  expect(grown).toBeLessThan(fixed);
  await expect(demo.locator('.chart .legend li')).toHaveCount(2);
  const picture = () => demo.locator('canvas').nth(1).evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const before = await picture();
  await press(demo, 'The shape of each blob');
  expect(await picture()).not.toBe(before);
});
