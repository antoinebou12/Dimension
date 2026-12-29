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
  const box = (await demo.locator('canvas').boundingBox())!;
  const size = Math.min(box.width / 1.12, box.height / 1.1);
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x + 0.124 * size, y + 0.05 * size);
  await page.mouse.down();
  await page.mouse.move(x + 0.4 * size, y - 0.1 * size, { steps: 5 });
  await page.mouse.up();
  // Farther away from the body, the same weight is harder to hold.
  await expect(demo.locator('.caption')).toContainText('on its way');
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
  await set(demo.getByLabel('Bend the elbow'), '130');
  await expect.poll(() => value('thick'), { timeout: 30_000 }).toBeGreaterThan(thick);
  expect(await value('volume')).toBeGreaterThan(98);
});

test('muscle-tendon: both muscles can pull at once, and overhead the triceps takes over', async ({ page }) => {
  test.slow();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'muscle-tendon');
  const value = async (name: string) => number(await read(name).textContent());
  await expect.poll(() => value('angle'), { timeout: 30_000 }).toBeGreaterThan(85);
  const alone = await value('biceps');
  await set(demo.getByLabel('Both muscles pull'), '40');
  await expect.poll(() => value('triceps'), { timeout: 30_000 }).toBeGreaterThan(300);
  expect(await value('biceps')).toBeGreaterThan(1.3 * alone);
  await expect(read('angle')).toHaveText(/^(89|90|91)°$/, { timeout: 30_000 });
  await set(demo.getByLabel('Both muscles pull'), '0');
  await set(demo.getByLabel('Lift the upper arm'), '165');
  await expect(demo.locator('.caption')).toContainText('the triceps has to hold', { timeout: 30_000 });
  // Without any signal, the arm falls.
  await demo.getByText('You are the nerve').click();
  await set(demo.getByLabel('Lift the upper arm'), '0');
  await set(demo.getByLabel('Signal to the biceps'), '0');
  await expect.poll(() => value('angle'), { timeout: 30_000 }).toBeLessThan(20);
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
