import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({
  muscles: 'muscles',
  'muscle-tendon': 'muscle-tendon',
  'muscle-tendon-balance': 'muscle-tendon',
  'muscles-design': 'muscles',
  'muscles-force': 'muscles',
  'muscles-signal': 'muscles',
  'muscles-flesh': 'muscles',
  'muscles-pennate': 'muscles',
});

const NAMES = ['Front shoulder', 'Back shoulder', 'Biceps', 'Brachialis', 'Long triceps', 'Short triceps'];

test('muscles: the hand follows the ring, and the muscles pull much harder than the weight', async ({ page }) => {
  // Without the exercise, the ring rests at a known place in front of the body.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'muscles');
  const active = async (name: string) =>
    number(await demo.locator('.bar-row', { hasText: name }).locator('.bar-value').textContent());
  await set(demo.getByLabel('Weight in the hand'), '10');
  await expect(read('weight')).toHaveText('98 N');
  await expect.poll(async () => number(await read('times').textContent())).toBeGreaterThan(5);
  await expect(demo.locator('.caption')).toContainText('holds still');
  const before = await active('Front shoulder');
  // The camera follows the arm, so look for the ring: the pointer becomes a hand around it. Take the
  // middle, because the camera may still move a little.
  const canvas = demo.locator('canvas');
  await canvas.scrollIntoViewIfNeeded();
  const [x, y, wide, high] = await canvas.evaluate((c) => {
    const box = c.getBoundingClientRect();
    const hits: number[][] = [];
    for (let y = box.top + 20; y < box.bottom; y += 25) {
      for (let x = box.left + 20; x < box.right; x += 25) {
        c.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y }));
        if (c.style.cursor === 'grab') hits.push([x, y]);
      }
    }
    if (!hits.length) throw new Error('there is no ring');
    const middle = [0, 1].map((k) => hits.reduce((sum, hit) => sum + hit[k], 0) / hits.length);
    return [...middle, box.width, box.height];
  });
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 0.45 * wide, y - 0.2 * high, { steps: 5 });
  await page.mouse.up();
  // Farther away from the body, the same weight is harder to hold.
  await expect.poll(() => active('Front shoulder'), { timeout: 20_000 }).toBeGreaterThan(before + 15);
  await expect(demo.locator('.caption')).toContainText('holds still', { timeout: 20_000 });
  expect(await active('Front shoulder')).toBeGreaterThan(before + 15);
});

test('muscles: without signals, all muscles get slack and the arm falls', async ({ page }) => {
  const { demo } = await openDemo(page, 'muscles');
  await demo.getByLabel('The nerves send signals').uncheck();
  await expect(demo.locator('.caption')).toContainText('No signal, no pull');
  await expect.poll(() => demo.locator('.bar-value').allTextContents(), { timeout: 20_000 }).toEqual(NAMES.map(() => '0 %'));
  // Tense muscles are all active, also the ones that would rest.
  await demo.getByLabel('The nerves send signals').check();
  await set(demo.getByLabel('Tense all muscles'), '30');
  await expect
    .poll(async () => Math.min(...(await demo.locator('.bar-value').allTextContents()).map(number)), { timeout: 20_000 })
    .toBeGreaterThan(25);
});

test('muscles: a weight that is too heavy goes down', async ({ page }) => {
  test.slow();
  const { demo } = await openDemo(page, 'muscles');
  await set(demo.getByLabel('Weight in the hand'), '25');
  await expect(demo.locator('.caption')).toContainText('Too heavy', { timeout: 40_000 });
});

test('muscle-tendon: a heavier weight needs more pull, and the bellies keep their volume', async ({ page }) => {
  test.slow();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'muscle-tendon');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByLabel('Weight in the hand'), '2');
  await set(demo.getByLabel('Bend the elbow'), '90');
  await expect(read('angle')).toHaveText('90°', { timeout: 30_000 });
  await expect(demo.locator('.caption')).toContainText('holds still', { timeout: 30_000 });
  const [pull, thick] = [await value('biceps'), await value('thick')];
  await set(demo.getByLabel('Weight in the hand'), '8');
  await expect.poll(() => value('biceps'), { timeout: 30_000 }).toBeGreaterThan(2.5 * pull);
  // 8 kg are 78 N. The biceps pulls much harder, because its lever is so short.
  expect(await value('biceps')).toBeGreaterThan(500);
  // A short muscle is weak, so the arm only gets this far with less weight.
  await set(demo.getByLabel('Weight in the hand'), '3');
  await set(demo.getByLabel('Bend the elbow'), '130');
  await expect.poll(() => value('thick'), { timeout: 30_000 }).toBeGreaterThan(thick);
  expect(await value('volume')).toBeGreaterThan(98);
  // Both at once: the biceps now also works against the triceps.
  await expect(read('angle')).toHaveText('130°', { timeout: 30_000 });
  await expect(demo.locator('.caption')).toContainText('holds still', { timeout: 30_000 });
  const alone = await value('biceps');
  await set(demo.getByLabel('Both muscles pull'), '40');
  await expect.poll(() => value('triceps'), { timeout: 30_000 }).toBeGreaterThan(200);
  await expect.poll(() => value('biceps'), { timeout: 30_000 }).toBeGreaterThan(alone);
});

test('muscle-tendon-balance: halving finds the length at which both forces are equal', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'muscle-tendon', 'muscle-tendon-balance');
  const value = async (name: string) => number(await read(name).textContent());
  const step = demo.getByRole('slider', { name: 'Halving' });
  await set(step, '0');
  const wide = await value('range');
  await set(step, '5');
  // Five times half as long.
  expect(Math.abs((await value('range')) - wide / 32)).toBeLessThan(0.1);
  await set(step, '16');
  expect(Math.abs((await value('fibers')) - (await value('tendon')))).toBeLessThan(3);
  const strong = await value('tendon');
  await set(demo.getByLabel('Activation'), '30');
  await set(step, '16');
  expect(await value('tendon')).toBeLessThan(0.6 * strong);
});

test('muscles-design: a biceps that is tied farther away pulls less, but gets shorter by more', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'muscles', 'muscles-design');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByLabel('Weight in the hand'), '5');
  const [arm, pull, way] = [await value('arm'), await value('pull'), await value('way')];
  await set(demo.getByLabel('The biceps is tied to the bone'), '10');
  expect(await value('arm')).toBeGreaterThan(1.5 * arm);
  expect(await value('pull')).toBeLessThan(pull);
  expect(await value('way')).toBeGreaterThan(1.3 * way);
  // More weight needs more torque.
  const needed = await value('needed');
  await set(demo.getByLabel('Weight in the hand'), '10');
  expect(await value('needed')).toBeGreaterThan(1.5 * needed);
});

test('muscles-design: each step adds something to the arm', async ({ page }) => {
  const { demo } = await openDemo(page, 'muscles', 'muscles-design');
  const slider = demo.getByRole('slider', { name: 'Step' });
  const [texts, pictures] = [new Set<string>(), new Set<string>()];
  for (let step = 0; step <= 6; step++) {
    await set(slider, String(step));
    texts.add((await demo.locator('.caption').textContent())!);
    pictures.add(await snapshot(demo));
  }
  expect([texts.size, pictures.size]).toEqual([7, 7]);
});

test('muscles-force: length and speed both make a muscle weaker', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'muscles', 'muscles-force');
  await expect(read('force')).toHaveText('1000 N');
  await set(demo.getByRole('slider', { name: 'Speed' }), '100');
  await expect(read('force')).toHaveText('0 N');
  await set(demo.getByRole('slider', { name: 'Speed' }), '-50');
  expect(number(await read('force').textContent())).toBeGreaterThan(1300);
  await set(demo.getByRole('slider', { name: 'Speed' }), '30');
  expect(number(await read('power').textContent())).toBeGreaterThan(100);
  // Without a signal, only a stretched muscle pulls.
  await set(demo.getByRole('slider', { name: 'Activation' }), '0');
  await expect(read('force')).toHaveText('0 N');
  await set(demo.getByRole('slider', { name: 'Length' }), '160');
  await expect(read('force')).toHaveText('1000 N');
  // Drag the first plot back to a short muscle.
  const box = (await demo.locator('canvas').nth(1).boundingBox())!;
  await page.mouse.click(box.x + 0.3 * box.width, box.y + 0.5 * box.height);
  await expect(read('force')).toHaveText('0 N');
});

test('muscles-signal: a fast signal leaves no time to relax', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'muscles', 'muscles-signal');
  const least = async () => number(await read('least').textContent());
  expect(await least()).toBeLessThan(5);
  await set(demo.getByLabel('On and off'), '20');
  await expect.poll(least, { timeout: 30_000 }).toBeGreaterThan(30);
  // The muscle rests after the last signal.
  await demo.getByLabel('Switch by itself').uncheck();
  await expect(read('active')).toHaveText('0 %', { timeout: 20_000 });
  await demo.locator('canvas').hover();
  await page.mouse.down();
  await expect(read('active')).toHaveText('100 %', { timeout: 20_000 });
  await page.mouse.up();
});

test('muscles-flesh: an active muscle gets thick because it keeps its volume', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'muscles', 'muscles-flesh');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByRole('slider', { name: 'Activation' }), '80');
  await expect.poll(() => value('length'), { timeout: 30_000 }).toBeLessThan(75);
  expect(await value('thick')).toBeGreaterThan(115);
  expect(Math.abs((await value('volume')) - 100)).toBeLessThan(2);
  await demo.getByLabel('The muscle keeps its volume').uncheck();
  await expect.poll(() => value('volume'), { timeout: 30_000 }).toBeLessThan(75);
  await demo.getByLabel('The muscle keeps its volume').check();
  await expect.poll(() => value('volume'), { timeout: 30_000 }).toBeGreaterThan(97);
  await set(demo.getByRole('slider', { name: 'Weight' }), '20');
  await expect.poll(() => value('length'), { timeout: 30_000 }).toBeGreaterThan(80);
});

test('muscles-pennate: slanted fibers hold more and lift by less', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'muscles', 'muscles-pennate');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByLabel('Angle of the fibers'), '35');
  await expect.poll(() => value('up2')).toBeGreaterThan(1);
  expect(await value('slanted')).toBeGreaterThan(1.7 * (await value('straight')));
  await expect.poll(() => value('up'), { timeout: 20_000 }).toBeGreaterThan(1.3 * (await value('up2')));
  await set(demo.getByRole('slider', { name: 'Weight' }), '35');
  await expect(demo.locator('.caption')).toContainText('Too heavy for the straight fibers');
});

test('muscle-tendon: a tired biceps gets a stronger signal, until the arm goes down', async ({ page }) => {
  test.slow();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'muscle-tendon');
  const value = async (name: string) => number(await read(name).textContent());
  await set(demo.getByLabel('Weight in the hand'), '8');
  await expect(read('angle')).toHaveText('90°', { timeout: 30_000 });
  await demo.getByLabel('They get tired').check();
  await expect.poll(() => value('left'), { timeout: 40_000 }).toBeLessThan(80);
  await expect.poll(() => value('angle'), { timeout: 60_000 }).toBeLessThan(75);
  // Fresh again.
  await demo.getByLabel('They get tired').uncheck();
  await expect(read('left')).toHaveText('100 %');
});
