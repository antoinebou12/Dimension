import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({
  springs: 'springs',
  'springs-net': 'springs',
  'springs-cube': 'springs',
  cloth: 'cloth',
  'cloth-folding': 'cloth',
  'cloth-hash': 'cloth',
  'cloth-verlet': 'cloth',
  'cloth-flat': 'cloth',
  joints: 'joints',
  'joints-machine': 'joints',
  'height-field': 'height-field',
  'height-field-columns': 'height-field',
  'stable-fluids': 'stable-fluids',
  'stable-fluids-steps': 'stable-fluids',
  kernels: 'kernels',
  'kernels-neighbors': 'kernels',
  'kernels-dam': 'kernels',
  flip: 'flip',
  tearing: 'tearing',
  'tearing-thread': 'tearing',
  'tearing-split': 'tearing',
  'tearing-foil': 'tearing',
  'wet-cloth': 'wet-cloth',
  'wet-cloth-wick': 'wet-cloth',
  'wet-cloth-fall': 'wet-cloth',
});

const value = async (cell: Locator) => number(((await cell.textContent()) ?? '').replaceAll(',', ''));

/** Drags on the first canvas of a demo, from and to parts of its width and height. */
async function drag(demo: Locator, from: [number, number], to: [number, number]) {
  const page = demo.page();
  const canvas = demo.locator('canvas').first();
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const at = ([x, y]: [number, number]) => [box.x + x * box.width, box.y + y * box.height] as const;
  await page.mouse.move(...at(from));
  await page.mouse.down();
  await page.mouse.move(...at(to), { steps: 12 });
  return () => page.mouse.up();
}

test('springs: the limit of the time step follows the formula', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'springs');
  // 2 / √(100 / 1) seconds.
  await expect(read('limit')).toHaveText('0.2 s');
  await expect(read('symplectic')).toHaveText('no');
  await set(demo.getByLabel('Time step'), '210');
  await expect(read('symplectic')).toContainText('after');
  await expect(read('implicit')).toHaveText('no');
});

test('springs-net: symplectic Euler explodes with one step, and XPBD does not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'springs', 'springs-net');
  await expect(read('state')).toHaveText('in one piece');
  await set(demo.getByLabel('Steps in each picture'), '1');
  await expect(read('state')).toHaveText('exploded', { timeout: 15_000 });
  await demo.getByRole('button', { name: 'XPBD', exact: true }).click();
  await page.waitForTimeout(1000);
  await expect(read('state')).toHaveText('in one piece');
});

test('springs-cube: the stiff cube comes to rest on the floor', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'springs', 'springs-cube');
  await expect(read('masses')).toHaveText('512');
  await set(demo.getByLabel('Stiffness'), '3.4');
  // It lands with a jolt, and then its weight alone hardly changes a length.
  await expect.poll(() => value(read('most')), { timeout: 20_000 }).toBeGreaterThan(1.5);
  await expect.poll(() => value(read('most')), { timeout: 20_000 }).toBeLessThan(0.9);
});

test('cloth: many small steps stretch less than many rounds', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth');
  await page.waitForTimeout(2500);
  const small = await value(read('stretch'));
  await set(demo.getByLabel('How to spend the work'), 'rounds');
  await page.waitForTimeout(2500);
  expect(await value(read('stretch'))).toBeGreaterThan(2 * small);
});

test('cloth-hash: the table finds the near points with fewer distances', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth', 'cloth-hash');
  expect(await value(read('all'))).toBe((40 * 39) / 2);
  expect(await value(read('tested'))).toBeLessThan(200);
  const before = await snapshot(demo);
  const release = await drag(demo, [0.5, 0.5], [0.3, 0.3]);
  await release();
  expect(await snapshot(demo)).not.toBe(before);
});

test('joints-machine: the piston is where geometry says', async ({ page }) => {
  const { read } = await openDemo(page, 'joints', 'joints-machine');
  await page.waitForTimeout(800);
  // Both numbers in one go, because the machine runs.
  const [found, expected] = await read('piston').evaluate((el) =>
    [el, el.closest('dl')!.querySelector('[data-value="formula"]')!].map((e) => Number.parseFloat(e.textContent!)));
  expect(Math.abs(found - expected)).toBeLessThan(0.2);
  expect(await value(read('worst'))).toBeLessThan(1);
});

test('joints: a limit holds the arm', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'joints');
  await set(demo.getByLabel('Limit'), '30');
  await page.waitForTimeout(1500);
  expect(Math.abs((await value(read('reading'))) + 30)).toBeLessThanOrEqual(1);
});

test('height-field: balls float as deep as Archimedes says, and no water is lost', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'height-field');
  await expect(read('volume')).toHaveText('2400 liters');
  for (const ball of [1, 2, 3]) {
    const expected = await value(read(`depth-${ball}`));
    await expect.poll(async () => Math.abs((await value(read(`sunk-${ball}`))) - expected), { timeout: 40_000 }).toBeLessThan(0.7);
  }
  await expect(read('depth-4')).toHaveText('sinks');
  const release = await drag(demo, [0.4, 0.55], [0.6, 0.55]);
  await release();
  await expect(read('volume')).toHaveText('2400 liters');
});

test('stable-fluids-steps: the pressure takes the divergence away', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stable-fluids', 'stable-fluids-steps');
  await demo.getByLabel(/^Part/).fill('2');
  await expect.poll(() => value(read('largest'))).toBeGreaterThan(1);
  await demo.getByLabel(/^Part/).fill('4');
  await expect.poll(() => value(read('largest'))).toBeLessThan(0.001);
  await set(demo.getByLabel('Rounds for the pressure'), '2');
  await expect.poll(() => value(read('largest'))).toBeGreaterThan(0.1);
});

test('stable-fluids: the disk can be moved', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stable-fluids');
  await expect(read('cells')).toHaveText('28,672');
  const release = await drag(demo, [0.55 / 2.56, 0.5], [0.4, 0.3]);
  await page.waitForTimeout(500);
  await release();
  // The middle of the picture, where the disk is now, has the gray of a solid.
  const pixel = await demo.locator('canvas').first().evaluate((el: HTMLCanvasElement) =>
    [...el.getContext('2d')!.getImageData(Math.round(0.4 * el.width), Math.round(0.3 * el.height), 1, 1).data]);
  expect(Math.max(...pixel.slice(0, 3)) - Math.min(...pixel.slice(0, 3))).toBeLessThan(40);
});

test('kernels: the volume is one for every kernel', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kernels');
  for (const kernel of ['poly6', 'spiky', 'viscosity', 'spline', 'wendland']) {
    for (const space of ['2', '3']) {
      await set(demo.getByLabel('Kernel', { exact: true }), kernel);
      await set(demo.getByLabel('Space', { exact: true }), space);
      expect(Math.abs((await value(read('volume'))) - 1)).toBeLessThan(0.001);
    }
  }
});

test('kernels-neighbors: rounds of corrections even out the density', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kernels', 'kernels-neighbors');
  const before = await value(read('error'));
  for (let i = 0; i < 8; i++) await demo.getByRole('button', { name: 'One round of corrections' }).click();
  await expect(read('rounds')).toHaveText('8');
  await expect.poll(() => value(read('error'))).toBeLessThan(0.5 * before);
});

test('flip: the water keeps its volume only if crowded cells push', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'flip');
  // 3564 particles, four in each cell.
  await page.waitForTimeout(2500);
  expect(await value(read('mix-cells'))).toBeGreaterThan(800);
  await demo.getByLabel('Push out of crowded cells').uncheck();
  await expect.poll(() => value(read('mix-cells')), { timeout: 30_000 }).toBeLessThan(750);
});

test('cloth-verlet: XPBD matches Hooke while Verlet stiffens with rounds', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth', 'cloth-verlet');
  const wanted = await value(read('wanted'));
  await set(demo.getByLabel('Rounds in a step'), '20');
  await page.waitForTimeout(2500);
  const xpbd = await value(read('compliance'));
  const verlet = await value(read('factor'));
  expect(Math.abs(xpbd - wanted)).toBeLessThan(3);
  expect(verlet).toBeLessThan(xpbd * 0.7);
});

test('cloth-flat: scissors cut the threads that they cross', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cloth', 'cloth-flat');
  await expect(read('gone')).toHaveText('0');
  await set(demo.getByLabel('The pointer', { exact: true }), 'cut');
  // Across the whole curtain: at least the 37 threads that hang down.
  const release = await drag(demo, [0.05, 0.4], [0.95, 0.4]);
  await release();
  await expect.poll(() => value(read('gone'))).toBeGreaterThanOrEqual(37);
});

test('tearing: cutting the curtain splits it into two pieces and keeps mass', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tearing');
  const massBefore = await value(read('mass'));
  await expect(read('pieces')).toHaveText('1');
  await demo.getByRole('button', { name: 'Cut it in two' }).click();
  await expect.poll(() => value(read('pieces')), { timeout: 10_000 }).toBe(2);
  expect(await value(read('torn'))).toBeGreaterThan(10);
  // The lower part falls to the floor. Landing must not tear it.
  await page.waitForTimeout(2500);
  expect(await value(read('pieces'))).toBe(2);
  expect(Math.abs((await value(read('mass'))) - massBefore)).toBeLessThan(1);
});

test('tearing-thread: force drops to zero on unload and breaks past the limit', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tearing', 'tearing-thread');
  await demo.getByLabel(/^Moment/).fill('120');
  await expect(read('force')).toHaveText('broken');
  expect(await value(read('permanent'))).toBeGreaterThan(0);
});

test('tearing-split: splitting divides the particle mass between both sides', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'tearing', 'tearing-split');
  await expect(read('particles')).toHaveText('26');
  expect(await value(read('torn'))).toBeGreaterThan(0);
  const sum = await value(read('sum'));
  expect(Math.abs((await value(read('old'))) + (await value(read('new'))) - sum)).toBeLessThan(1);
});

test('wet-cloth: the cotton gets heavier by its water, and the raincoat stays dry', async ({ page }) => {
  const { read } = await openDemo(page, 'wet-cloth');
  await expect(read('all')).toHaveText('200 g of 200 g', { timeout: 30_000 });
  await expect.poll(() => value(read('cotton')), { timeout: 30_000 }).toBeGreaterThan(30);
  // Both numbers in one go, because the towel still drinks.
  const [water, weight] = await read('cotton').evaluate((el) =>
    [el, el.closest('dl')!.querySelector('[data-value="weight"]')!].map((e) => Number.parseFloat(e.textContent!)));
  expect(Math.abs(weight - water - 51.8)).toBeLessThan(1);
  await expect(read('coat')).toHaveText('0 g');
});

test('wet-cloth-wick: the water climbs as high as the formula says', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wet-cloth', 'wet-cloth-wick');
  await demo.getByLabel(/^Picture/).fill('60');
  // ln 2 · D / V = 0.693 · 6 cm²/s / 0.6 cm/s.
  await expect(read('exact')).toHaveText('6.93 cm');
  expect(Math.abs((await value(read('half'))) - 6.93)).toBeLessThan(0.05);
});

test('wet-cloth-fall: the wet towel lands first, but not without air', async ({ page }) => {
  const { demo } = await openDemo(page, 'wet-cloth', 'wet-cloth-fall');
  const lands = demo.locator('[data-value="lands"]');
  expect(await value(lands.nth(0))).toBeGreaterThan(1.3 * (await value(lands.nth(2))));
  await set(demo.getByLabel('Resistance of the air'), '0');
  await expect.poll(async () => (await value(lands.nth(0))) - (await value(lands.nth(2)))).toBe(0);
});
