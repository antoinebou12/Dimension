import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({
  'electric-field': 'electric-field',
  'electric-field-flux': 'electric-field',
  'magnetic-field': 'magnetic-field',
  'magnetic-field-particle': 'magnetic-field',
  waves: 'waves',
  'waves-string': 'waves',
  diffusion: 'diffusion',
  'diffusion-solvers': 'diffusion',
  'diffusion-blend': 'diffusion',
});

test('electric-field: a flying charge keeps its energy', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'electric-field');
  await demo.getByRole('button', { name: 'Two plates' }).click();
  const energy = number(await read('energy').textContent());
  await demo.getByRole('button', { name: 'Let the test charge go' }).click();
  await expect.poll(async () => number(await read('speed').textContent())).toBeGreaterThan(5);
  expect(Math.abs(number(await read('energy').textContent()) / energy - 1)).toBeLessThan(0.01);
});

test('electric-field-flux: only the charge inside counts', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'electric-field', 'electric-field-flux');
  await expect(read('inside')).toHaveText('2 nC');
  // 2 nC / ε₀, for the sum over the patches and for the law.
  await expect(read('counted')).toHaveText('225.9 V·m');
  await expect(read('gauss')).toHaveText('225.9 V·m');
  // The sphere moves, but the same charge is inside.
  await set(demo.getByLabel('Place of the sphere'), '-6');
  await expect(read('counted')).toHaveText('225.9 V·m');
  // A small sphere between the charges.
  await set(demo.getByLabel('Radius of the sphere'), '3');
  await set(demo.getByLabel('Place of the sphere'), '0');
  await expect(read('inside')).toHaveText('0 nC');
  await expect(read('counted')).toHaveText('0.0 V·m');
});

test('magnetic-field: the pieces of wire give the numbers of the formulas', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'magnetic-field');
  for (const scene of ['Helmholtz pair', 'One loop', 'Coil', 'Two wires']) {
    await demo.getByRole('button', { name: scene }).click();
    const formula = number(await read('formula').textContent());
    expect(formula).toBeGreaterThan(0.1);
    expect(Math.abs(number(await read('middle').textContent()) / formula - 1)).toBeLessThan(0.01);
  }
});

test('magnetic-field: the green dot moves in the cut, and 3D shows the field there', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'magnetic-field');
  const [wires, cut] = [0, 1].map((i) => demo.locator('canvas').nth(i));
  await expect(cut).toBeHidden();
  const seen = await wires.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const before = await read('here').textContent();
  await demo.getByRole('button', { name: '2D' }).click();
  await expect(wires).toBeHidden();
  const box = (await cut.boundingBox())!;
  await page.mouse.click(box.x + 0.62 * box.width, box.y + 0.3 * box.height);
  await expect(read('here')).not.toHaveText(before!);
  await demo.getByRole('button', { name: '3D' }).click();
  await expect.poll(() => wires.evaluate((el: HTMLCanvasElement) => el.toDataURL())).not.toBe(seen);
});

test('magnetic-field-particle: Boris keeps the energy and Euler does not', async ({ page }) => {
  const { read } = await openDemo(page, 'magnetic-field', 'magnetic-field-particle');
  await expect.poll(async () => number(await read('euler').textContent()), { timeout: 15_000 }).toBeGreaterThan(200);
  await expect(read('boris')).toHaveText('100.000%');
});

test('electric-field: in 3D, a drag moves a charge over the hill', async ({ page }) => {
  // Without motion, the test charge does not fly away on its own, so it is always at the same place.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'electric-field');
  const volts = async () => number(await read('volts').textContent());
  const canvas = demo.locator('canvas').first();
  // On the map, the plus charge is at (−6, 0) of a picture that is at least 30 × 19 centimeters.
  await demo.getByRole('button', { name: '2D' }).click();
  const box = (await canvas.boundingBox())!;
  const scale = Math.min(box.width / 30, box.height / 19);
  const place = (x: number, y: number) => [box.x + box.width / 2 + x * scale, box.y + box.height / 2 - y * scale] as const;
  await page.waitForTimeout(1000);
  const before = await volts();
  await page.mouse.move(...place(-6, 0));
  await page.mouse.down();
  await page.mouse.move(...place(-4, 4), { steps: 5 });
  await page.mouse.up();
  await expect.poll(volts).toBeGreaterThan(before + 100);
  // The hill is the same function, so the numbers do not change with the view. A drag beside it turns the picture.
  const near = await volts();
  await demo.getByRole('button', { name: '3D' }).click();
  await page.waitForTimeout(1000);
  const seen = await snapshot(demo);
  await page.mouse.move(box.x + 12, box.y + 40);
  await page.mouse.down();
  await page.mouse.move(box.x + 90, box.y + 40, { steps: 5 });
  await page.mouse.up();
  await expect.poll(() => snapshot(demo)).not.toBe(seen);
  expect(await volts()).toBe(near);
});

test('waves: bright bands and bent waves are where the formulas say', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'waves');
  const compare = async (scene: string, difference: number) => {
    const found = async () => {
      const text = await read(`${scene}-found`).textContent();
      return Math.abs(number(text) - number(await read(`${scene}-formula`).textContent()));
    };
    // The waves need a few seconds to get there.
    await expect.poll(found, { timeout: 40_000 }).toBeLessThan(difference);
  };
  await compare('sources', 2);
  await demo.getByRole('button', { name: 'Slower water' }).click();
  await compare('slab', 1.5);
});

test('waves-string: a string plucked at one third has no tone 3', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'waves', 'waves-string');
  await set(demo.getByLabel('Place of the finger'), '40');
  await expect(demo.locator('.caption')).toContainText('Tones 3, 6 and 9 are not in the string');
  await demo.getByRole('button', { name: 'Tone 3' }).click();
  await expect(read('tone')).toHaveText('330 Hz');
});

test('diffusion: on the plate the pointer heats, and beside it the picture turns', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diffusion');
  await demo.getByLabel('A flame moves around by itself').uncheck();
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('high')).toHaveText('20.0 °C');
  const canvas = demo.locator('canvas').first();
  await canvas.evaluate((el) => el.scrollIntoView({ block: 'center' }));
  const box = (await canvas.boundingBox())!;
  const drag = async (x: number, y: number) => {
    await page.mouse.move(box.x + x * box.width, box.y + y * box.height);
    await page.mouse.down();
    await page.mouse.move(box.x + (x + 0.05) * box.width, box.y + y * box.height, { steps: 5 });
    await page.waitForTimeout(200);
    await page.mouse.up();
  };
  const seen = await snapshot(demo);
  await drag(0.02, 0.92);
  await expect.poll(() => snapshot(demo)).not.toBe(seen);
  await expect(read('high')).toHaveText('20.0 °C');
  await drag(0.5, 0.55);
  await expect.poll(async () => number(await read('mean').textContent())).toBeGreaterThan(20.5);
});

test('diffusion: heat stays in the plate, until the steps are too long', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diffusion');
  await demo.getByLabel('A flame moves around by itself').uncheck();
  const mean = await read('mean').textContent();
  expect(number(mean)).toBeGreaterThan(20);
  await page.waitForTimeout(500);
  await expect(read('mean')).toHaveText(mean!);
  await demo.getByLabel('A flame moves around by itself').check();
  await set(demo.getByLabel('Length of a step'), '3');
  await expect(demo.locator('.caption')).toContainText('more than 100,000 degrees', { timeout: 20_000 });
  // The same step is harmless for the implicit method.
  await demo.getByRole('button', { name: 'Implicit steps' }).click();
  await page.waitForTimeout(500);
  expect(number(await read('high').textContent())).toBeLessThanOrEqual(100);
});

test('diffusion-solvers: multigrid wins and Jacobi is slow', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diffusion', 'diffusion-solvers');
  await set(demo.getByLabel('Passes over the grid'), '70');
  const error = async (solver: string) => number(await read(`${solver}-error`).textContent());
  expect(await error('jacobi')).toBeGreaterThan(50);
  expect(await error('relaxed')).toBeLessThan(10);
  expect(await error('conjugate')).toBeLessThan(10);
  expect(await error('multigrid')).toBeLessThan(0.001);
});

test('diffusion-blend: the balloon can move', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'diffusion', 'diffusion-blend');
  await expect(read('iterations')).not.toHaveText('–');
  const blended = demo.locator('canvas').nth(3);
  const picture = () => blended.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const [source, before] = [await snapshot(demo), await picture()];
  await set(demo.getByLabel('Left to right'), '80');
  expect(await picture()).not.toBe(before);
  expect(await snapshot(demo)).toBe(source);
});
