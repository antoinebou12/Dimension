import { test, expect, type Page } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

// `BROWSER_CHANNEL=chrome` uses the browser of this computer, which can reach the graphics card.
const channel = process.env.BROWSER_CHANNEL || undefined;
test.use({
  channel,
  launchOptions: {
    args: ['--enable-unsafe-webgpu', '--ignore-gpu-blocklist'],
    executablePath: channel ? undefined : process.env.CHROMIUM_PATH || undefined,
  },
});

demos({ 'gpu-rigid': 'gpu-rigid', 'gpu-grid': 'gpu-rigid', 'gpu-colors': 'gpu-rigid' });

/** Opens the page and skips the test if there is no graphics card. */
async function openCard(page: Page) {
  // A minute of bodies takes a while if others use the card, too.
  test.setTimeout(90_000);
  const opened = await openDemo(page, 'gpu-rigid');
  await expect(opened.demo).toHaveAttribute('data-card', /./, { timeout: 30_000 });
  test.skip((await opened.demo.getAttribute('data-card')) === 'none', 'this browser has no WebGPU adapter');
  /** Restarts the scene and lets it run for some more seconds. */
  const run = async (scene: string, bodies: string, seconds: number) => {
    await set(opened.demo.getByLabel('Bodies', { exact: true }), bodies);
    await opened.demo.getByRole('button', { name: scene, exact: true }).click();
    await expect.poll(async () => number(await opened.read('clock').textContent())).toBeLessThan(3);
    for (let i = 0; i < seconds; i += 10) await opened.demo.getByRole('button', { name: 'Ten seconds later' }).click();
    await expect.poll(async () => number(await opened.read('clock').textContent()), { timeout: 60_000 }).toBeGreaterThanOrEqual(seconds);
  };
  return { ...opened, run };
}

test('gpu-rigid: without a graphics card, the page says what it needs', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(Navigator.prototype, 'gpu', { value: undefined }));
  const { demo } = await openDemo(page, 'gpu-rigid');
  await expect(demo).toHaveAttribute('data-card', 'none');
  await expect(demo.locator('.caption')).toContainText('WebGPU');
  await expect(demo.getByRole('button', { name: 'Pause' })).toBeHidden();
});

test('gpu-rigid: a pile comes to rest, and nobody falls through the floor', async ({ page }) => {
  const { run, read } = await openCard(page);
  await run('Rain', '5000', 20);
  await expect(read('speed')).toContainText('mm/s');
  expect(number(await read('speed').textContent())).toBeLessThan(5);
  expect(number(await read('overlap').textContent())).toBeLessThan(30);
  await expect(read('lost')).toHaveText('0');
});

test('gpu-rigid: a pyramid stands still until a ball hits it', async ({ page }) => {
  const { demo, run, read } = await openCard(page);
  await run('Pyramid', '2000', 60);
  await expect(read('speed')).toContainText('mm/s');
  expect(number(await read('speed').textContent())).toBeLessThan(0.5);
  expect(number(await read('overlap').textContent())).toBeLessThan(3);
  await demo.getByRole('button', { name: 'Throw a ball' }).click();
  await expect(read('speed')).toContainText(' m/s');
  await expect(read('lost')).toHaveText('0');
});

test('gpu-rigid: a tower of 15 boxes stands, as the page says', async ({ page }) => {
  await openCard(page);
  const highest = await page.evaluate(async () => {
    const load = (name: string) => import(new URL(`../${name}.js`, location.href).href);
    const [{ openCard }, { Runner }, { GpuBodies }] = [await load('js/gpu/device'), await load('js/gpu/runner'), await load('pkg/demos')];
    const lab = new GpuBodies('stack', 15, 6);
    const world = await Runner.create(await openCard(), lab);
    for (let second = 0; second < 30; second++) {
      for (let i = 0; i < 60; i++) world.step(false);
      await world.read([lab.results()[2]], () => {});
    }
    return world.read([lab.results()[0]], (bytes: ArrayBuffer) => new Float32Array(bytes).slice(-16)[1]);
  });
  expect(highest).toBeCloseTo(7.25, 1);
});

test('gpu-rigid: boxes and balls keep their momentum when they crash', async ({ page }) => {
  await openCard(page);
  const [before, after, touched] = await page.evaluate(async () => {
    const load = (name: string) => import(new URL(`../${name}.js`, location.href).href);
    const [{ openCard }, { Runner }, { GpuBodies }] = [await load('js/gpu/device'), await load('js/gpu/runner'), await load('pkg/demos')];
    const lab = new GpuBodies('crash', 3, 6);
    const world = await Runner.create(await openCard(), lab);
    const look = async () => {
      const bytes: ArrayBuffer = await world.read([lab.results()[0]], (all: ArrayBuffer) => all);
      const bodies = Array.from({ length: bytes.byteLength / 64 }, (_, i) => new Float32Array(bytes, 64 * i, 16)).slice(-lab.count);
      // The fourth number is one divided by the mass.
      return { momentum: [8, 9, 10].map((k) => bodies.reduce((sum, body) => sum + body[k] / body[3], 0)), first: bodies[0][8] };
    };
    const start = await look();
    for (let i = 0; i < 120; i++) world.step(false);
    const end = await look();
    return [start.momentum, end.momentum, Math.abs(end.first - start.first) > 0.5];
  });
  expect(touched).toBe(true);
  before.forEach((value: number, k: number) => expect(after[k]).toBeCloseTo(value, 2));
});

test('gpu-grid: the grid leaves out pairs that are far apart', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gpu-rigid', 'gpu-grid');
  for (let i = 0; i < 4; i++) {
    expect(number(await read('near').textContent())).toBeLessThan(number(await read('every').textContent()));
    await demo.getByRole('button', { name: 'Other places' }).click();
  }
  await set(demo.getByRole('slider', { name: /^Step/ }), '8');
  await expect(demo.locator('.caption')).toContainText('only looks at the balls');
});

test('gpu-colors: full pushes throw the pile away, shares are slow, colors are quick', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gpu-rigid', 'gpu-colors');
  await set(demo.getByRole('slider', { name: /^Round/ }), '16');
  const left = async (way: string) => number(await read(way).textContent());
  expect(await left('colors')).toBeLessThan(15);
  expect(await left('shares')).toBeGreaterThan(30);
  expect(await left('full')).toBeGreaterThan(300);
});
