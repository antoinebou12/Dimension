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

demos({ 'gpu-fluid': 'gpu-fluid', 'gpu-scatter': 'gpu-fluid', 'gpu-adding': 'gpu-fluid' });

/** Opens the page and skips the test if there is no graphics card. */
async function openCard(page: Page) {
  // A minute of water takes a while if others use the card, too.
  test.setTimeout(90_000);
  const opened = await openDemo(page, 'gpu-fluid');
  await expect(opened.demo).toHaveAttribute('data-card', /./, { timeout: 30_000 });
  test.skip((await opened.demo.getAttribute('data-card')) === 'none', 'this browser has no WebGPU adapter');
  return opened;
}

test('gpu-fluid: without a graphics card, the page says what it needs', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(Navigator.prototype, 'gpu', { value: undefined }));
  const { demo } = await openDemo(page, 'gpu-fluid');
  await expect(demo).toHaveAttribute('data-card', 'none');
  await expect(demo.locator('.caption')).toContainText('WebGPU');
  await expect(demo.getByRole('button', { name: 'Pause' })).toBeHidden();
});

test('gpu-fluid: after a minute, the water is as dense and as high as it should be', async ({ page }) => {
  const { demo, read } = await openCard(page);
  await set(demo.getByLabel('Particles', { exact: true }), '50000');
  for (let i = 0; i < 6; i++) await demo.getByRole('button', { name: 'Ten seconds later' }).click();
  await expect.poll(async () => number(await read('clock').textContent()), { timeout: 60_000 }).toBeGreaterThanOrEqual(60);
  await expect(read('lost')).toHaveText('0');
  expect(number(await read('density').textContent())).toBeGreaterThan(95);
  expect(number(await read('density').textContent())).toBeLessThan(105);
  // The block of 5.4 × 5.6 m now fills a tank of 16 m, and the mean is in the middle.
  const height = (5.4 * 5.6) / 16 / 2;
  expect(Math.abs(number(await read('height').textContent()) - height)).toBeLessThan(0.08 * height);
  await demo.getByRole('button', { name: 'Shake the tank' }).click();
  // The shaking only takes a short time, so look often.
  await expect.poll(async () => number(await read('speed').textContent()), { intervals: [50] }).toBeGreaterThan(1);
  await expect(read('lost')).toHaveText('0');
});

test('gpu-fluid: water that falls free keeps its speed, and a wall or a pillar keeps it out', async ({ page }) => {
  await openCard(page);
  const result = await page.evaluate(async () => {
    const load = (name: string) => import(new URL(`../${name}.js`, location.href).href);
    const [{ openCard }, { Runner }, { GpuWater }] = [await load('js/gpu/device'), await load('js/gpu/runner'), await load('pkg/demos')];
    const lab = new GpuWater('drop', 6000);
    const world = await Runner.create(await openCard(), lab);
    const [x, z] = lab.pillar();
    const look = async () => {
      const drops: Float32Array = await world.read([lab.drops()[0]], (bytes: ArrayBuffer) => new Float32Array(bytes));
      const [mean, worst] = [[0, 0, 0], { out: 0, pillar: Infinity, crowd: 0 }];
      const size = [4, 5, 2];
      for (let i = 0; i < drops.length; i += 20) {
        const place = [0, 1, 2].map((k) => (drops[i + k] - 2) * 0.1);
        place.forEach((x, k) => {
          mean[k] += (0.1 * drops[i + 4 + k]) / lab.count;
          worst.out = Math.max(worst.out, -x, x - size[k]);
        });
        worst.pillar = Math.min(worst.pillar, Math.hypot(place[0] - x, place[2] - z));
        worst.crowd = Math.max(worst.crowd, drops[i + 3] / 6);
      }
      return { mean, ...worst };
    };
    for (let i = 0; i < 30; i++) world.step(false, 0);
    const falling = await look();
    for (let i = 0; i < 270; i++) world.step(false, 0);
    return { falling, later: await look() };
  });
  // Half a second of free fall, with nothing to the sides.
  expect(result.falling.mean[1]).toBeCloseTo(-9.81 / 2, 1);
  expect(Math.abs(result.falling.mean[0]) + Math.abs(result.falling.mean[2])).toBeLessThan(0.01);
  expect(result.later.out).toBeLessThan(0.001);
  expect(result.later.pillar).toBeGreaterThan(0.499);
  expect(result.later.crowd).toBeLessThan(1.6);
});

test('gpu-scatter: nodes that collect never clash, but they look at much more', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gpu-fluid', 'gpu-scatter');
  expect(number(await read('clashes').textContent())).toBeGreaterThan(0);
  const looks = number(await read('looks').textContent());
  await demo.getByRole('button', { name: 'Nodes collect' }).click();
  await expect(read('clashes')).toHaveText('0');
  expect(number(await read('looks').textContent())).toBeGreaterThan(5 * looks);
});

test('gpu-adding: finer parts are more exact, until the number is full', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'gpu-fluid', 'gpu-adding');
  await set(demo.getByRole('slider', { name: /^Group/ }), '4');
  const error = async (parts: number) => {
    await set(demo.getByRole('slider', { name: /^Whole numbers/ }), String(parts));
    return number(await read('error').textContent());
  };
  const [coarse, fine, full] = [await error(3), await error(16), await error(30)];
  expect(fine).toBeLessThan(0.01 * coarse);
  expect(full).toBeGreaterThan(1);
  expect(number(await read('race').textContent())).toBeLessThan(0.5 * number(await read('right').textContent()));
});
