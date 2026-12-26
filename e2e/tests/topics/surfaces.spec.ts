import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  'geodesics-heat': 'geodesics',
  geodesics: 'geodesics',
  'geodesics-path': 'geodesics',
  'exact-cutting-signs': 'exact-cutting',
  'exact-cutting': 'exact-cutting',
});

const press = async (demo: Locator, name: string) => {
  await demo.getByRole('button', { name, exact: true }).click();
  await drawn(demo.page());
};

/** The number in a text like `3 103`, with thin spaces between the thousands. */
const whole = (text: string | null) => number((text ?? '').replaceAll('\u202f', ''));

test('geodesics-heat: no heat gets lost, however large the steps are', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'geodesics', 'geodesics-heat');
  await expect(read('left')).toHaveText('100.0000 %');
  await press(demo, 'Cool everything');
  await expect(demo.locator('.caption')).toHaveText('Everything is cold. Click on the shape.');
  await expect(read('hottest')).toHaveText('0.0 °C');
  // One step of the largest size warms the whole duck by the 10 degrees of a click.
  await set(demo.getByLabel('Time per step'), '1');
  await press(demo, 'Heat another point');
  await expect(read('coldest')).toHaveText('10.0 °C');
  await expect(read('hottest')).toHaveText('10.0 °C');
  await expect(read('left')).toHaveText('100.0000 %');
});

test('geodesics-heat: a click on the shape heats it, and turning does not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'geodesics', 'geodesics-heat');
  await press(demo, 'Cool everything');
  const box = (await demo.locator('canvas').boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + 0.6 * box.height];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 40, y);
  await page.mouse.up();
  await expect(read('hottest')).toHaveText('0.0 °C');
  await page.mouse.click(x, y);
  await expect.poll(async () => whole(await read('hottest').textContent())).toBeGreaterThan(10);
});

test('geodesics: every step has its own picture, and the start can move', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'geodesics');
  const seen = new Set<string>();
  for (const step of ['Heat', 'Direction', 'Start and end', 'Distance']) {
    await press(demo, step);
    seen.add(await snapshot(demo));
  }
  expect(seen.size).toBe(4);
  expect(whole(await read('vertices').textContent())).toBeGreaterThan(2000);
  await expect(read('solve')).toHaveText(/ ms$/);

  // The duck is 2.6 long, and no way over it is much longer than that.
  const far = async () => number(await read('far').textContent());
  expect(await far()).toBeGreaterThan(2);
  expect(await far()).toBeLessThan(3);
  await demo.getByLabel('Shape', { exact: true }).selectOption('ball');
  await drawn(page);
  // Half of a circle with the radius 1.
  expect(Math.abs((await far()) - Math.PI)).toBeLessThan(0.08);
  const before = await snapshot(demo);
  await press(demo, 'Start somewhere else');
  await expect.poll(() => snapshot(demo)).not.toBe(before);
  expect(Math.abs((await far()) - Math.PI)).toBeLessThan(0.08);
});

test('geodesics: more time for the heat makes the distances worse', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'geodesics');
  await press(demo, 'Distance');
  const short = number(await read('far').textContent());
  await set(demo.getByLabel('Time for the heat'), '3');
  expect(number(await read('far').textContent())).toBeGreaterThan(1.1 * short);
});

test('geodesics-path: straight is shortest, and the edges take longest', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'geodesics', 'geodesics-path');
  const lengths = async () => (await demo.locator('.bar-value').allTextContents()).map((t) => number(t));
  for (const shape of ['Duck', 'Knot', 'Ring', 'Ball']) {
    await press(demo, shape);
    for (const size of ['0.2', '0.1', '0.05']) {
      await set(demo.getByLabel('Triangles'), size);
      const [straight, over, along] = await lengths();
      expect(straight).toBeLessThan(over);
      expect(over).toBeLessThan(along);
      // The heat method is less exact with large triangles.
      const heat = number(await read('heat').textContent());
      expect(Math.abs(heat - over) / over).toBeLessThan(size === '0.05' ? 0.07 : 0.2);
    }
  }
  const before = await lengths();
  await press(demo, 'Two other points');
  expect(await lengths()).not.toEqual(before);
});

test('exact-cutting-signs: f32 is wrong next to the line and right far away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'exact-cutting', 'exact-cutting-signs');
  const wrong = async () => whole((await read('wrong').textContent())!.split(' of ')[0]);
  await expect(read('really')).toHaveText('64');
  expect(await wrong()).toBeGreaterThan(2000);
  let before = await wrong();
  for (const zoom of ['2', '4', '8']) {
    await set(demo.getByLabel('Distance of the points'), zoom);
    expect(await wrong()).toBeLessThan(before);
    before = await wrong();
  }
  expect(before).toBe(0);
  // The points of the diagonal stay on the line at every distance.
  await expect(read('really')).toHaveText('64');
});

test('exact-cutting: the four chains end as the page says', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'exact-cutting');
  const after = async (chain: string, step: string) => {
    await press(demo, chain);
    await set(demo.getByLabel(/^Cut \d/), step);
    // The exact solid is closed after every step.
    await expect(read('exact-open')).toHaveText('0');
  };
  const value = async (name: string) => whole(await read(name).textContent());

  await after('Turning cube', '24');
  await expect(read('rounded-open')).toHaveText('0');
  expect(Math.abs((await value('exact-volume')) - (await value('rounded-volume')))).toBeLessThan(1e-5);
  expect(await value('bits')).toBeLessThanOrEqual(195);

  await after('Flush tool', '24');
  await expect(read('rounded-time')).toHaveText('stopped');
  await expect(read('exact-time')).toHaveText(/ ms$/);

  await after('Cut and glue', '2');
  await expect(read('exact-volume')).toHaveText('8.0000000');
  await expect(read('rounded-open')).toHaveText('0');
  await expect(demo.locator('.caption')).toContainText('no clean cut in step 2');
  await after('Cut and glue', '10');
  await expect(read('exact-volume')).toHaveText('8.0000000');
  await expect(read('rounded-time')).toHaveText('stopped');

  await after('Slices', '16');
  await expect(read('exact-triangles')).toHaveText('0');
  expect(await value('rounded-triangles')).toBeGreaterThan(50);
});

test('exact-cutting: both pictures turn together', async ({ page }) => {
  const { demo } = await openDemo(page, 'exact-cutting');
  await set(demo.getByLabel(/^Cut \d/), '6');
  const right = demo.locator('canvas').nth(1);
  const picture = () => right.evaluate((canvas: HTMLCanvasElement) => canvas.toDataURL());
  const before = await picture();
  await demo.locator('canvas').first().focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(picture).not.toBe(before);
});

test('exact-cutting-bits: 26 bits are the most that fit', async ({ page }) => {
  // This demo has bars and no canvas, so the table above cannot test it.
  await page.setViewportSize({ width: 375, height: 800 });
  const { demo } = await openDemo(page, 'exact-cutting', 'exact-cutting-bits');
  const last = async () => number((await demo.locator('.bar-value').allTextContents()).at(-1)!);
  const say = demo.locator('.caption');
  expect(await last()).toBe(251);
  await expect(say).toContainText('Everything fits');
  await set(demo.getByLabel('Bits of the grid'), '27');
  expect(await last()).toBe(260);
  await expect(say).toContainText('has room for 255');
  await set(demo.getByLabel('Bits of the grid'), '12');
  expect(await last()).toBe(125);
  await expect(say).toContainText('the integers that Rust has are enough');
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
});
