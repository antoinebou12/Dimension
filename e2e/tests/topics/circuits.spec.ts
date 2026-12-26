import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  circuit: 'circuit',
  'circuit-matrix': 'circuit',
  plc: 'plc',
  'plc-timing': 'plc',
  drawing: 'drawing',
  'drawing-cuts': 'drawing',
});

test('circuit: a divider shares the voltage', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'circuit');
  await demo.getByRole('button', { name: 'Voltage divider' }).click();
  await drawn(page);
  await expect(read('volts-R2')).toHaveText('6.19 V'); // 9 V · 2.2 / 3.2
  await expect(read('amperes-R1')).toHaveText('2.81 mA');
  await expect(read('amperes-U')).toHaveText('−2.81 mA');
  await demo.getByRole('slider', { name: 'R2' }).fill('3'); // 1 kΩ
  await expect(read('volts-R2')).toHaveText('4.50 V');
});

test('circuit: a balanced bridge has no current in the middle', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'circuit');
  await demo.getByRole('button', { name: 'Wheatstone bridge' }).click();
  await drawn(page);
  expect(Math.abs(number(await read('volts-R5').textContent()))).toBeGreaterThan(0.1);
  await demo.getByRole('slider', { name: 'R4' }).fill('4'); // 2.2 kΩ, as R2
  await expect(read('amperes-R5')).toHaveText('0 A');
});

test('circuit: the rectifier keeps its output above 0', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'circuit');
  await demo.getByRole('button', { name: 'Rectifier' }).click();
  await expect.poll(async () => number(await read('volts-U').textContent()), { timeout: 15_000 }).toBeLessThan(-5);
  expect(number(await read('volts-R').textContent())).toBeGreaterThan(1);
});

test('circuit-matrix: each part changes its cells, and the solution fits', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'circuit', 'circuit-matrix');
  const changed = demo.locator('td.changed');
  const step = async (k: string) => {
    await demo.getByRole('slider', { name: 'Part' }).fill(k);
    await drawn(page);
  };
  await step('1');
  await expect(changed).toHaveCount(3); // two ones for the source, and its voltage
  await step('2');
  await expect(changed).toHaveText(['1', '−1', '−1', '1']);
  await step('3');
  await expect(changed).toHaveCount(1);
  await step('4');
  expect(await Promise.all(['v1', 'v2', 'i(U)'].map((name) => read(`answer-${name}`).textContent()))).toEqual(['9', '6.19', '−2.81']);
});

test('plc: a latch holds, and stop or a broken wire end it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'plc');
  await demo.getByRole('button', { name: 'Motor' }).click();
  await expect(read('bit-Motor')).toHaveText('on');
  await expect(read('bit-Start')).toHaveText('off');
  await expect(read('bit-Ready')).toHaveText('on', { timeout: 10_000 });
  await demo.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(read('bit-Motor')).toHaveText('off');
  await demo.getByRole('button', { name: 'Start', exact: true }).focus();
  await page.keyboard.press('Enter');
  await expect(read('bit-Motor')).toHaveText('on');
  await demo.getByLabel('Cut the wire of the stop button').check();
  await expect(read('bit-Motor')).toHaveText('off');
  await demo.getByRole('button', { name: 'Start', exact: true }).click();
  await expect(read('bit-Motor')).toHaveText('off');
});

test('plc: a single scan reads the wire', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'plc');
  await demo.getByRole('button', { name: 'Pause' }).click();
  await demo.getByRole('button', { name: 'Stop', exact: true }).click();
  await drawn(page);
  await expect(read('bit-Run')).toHaveText('on'); // the program does not know it yet
  await demo.getByRole('button', { name: 'One scan' }).click();
  await expect(read('bit-Run')).toHaveText('off');
  await expect(read('bit-Belt')).toHaveText('off');
});

test('plc: the conveyor stops for a full carton, and goes on', async ({ page }) => {
  const { read } = await openDemo(page, 'plc');
  await expect(read('bit-Full')).toHaveText('on', { timeout: 20_000 });
  await expect(read('bit-Belt')).toHaveText('off');
  await expect(read('bit-Belt')).toHaveText('on', { timeout: 10_000 });
  await expect(read('bit-Full')).toHaveText('off');
});

test('plc-timing: a short press is an edge, but too short for the timer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'plc', 'plc-timing');
  const hold = demo.getByRole('button', { name: 'Hold me' });
  await hold.click();
  await demo.getByRole('button', { name: 'Clear the count' }).click();
  await expect(read('count')).toHaveText('0');
  const edges = number(await read('edges').textContent());
  await hold.click();
  await expect(read('count')).toHaveText('1');
  expect(number(await read('edges').textContent())).toBe(edges + 1);
  await hold.hover();
  await page.mouse.down();
  await expect(read('late')).toHaveText('800 ms', { timeout: 10_000 });
  await page.mouse.up();
  await expect(read('late')).toHaveText('0 ms');
  await expect(read('count')).toHaveText('2');
});

test('drawing: shows the size, and both projections', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'drawing');
  await expect(read('size')).toHaveText('60 × 50 × 40 mm');
  // Two walls of a hole in the top and in the side view, and four in the front view.
  await expect(read('hidden')).toHaveText('8');
  const sheet = demo.locator('canvas').nth(1);
  const picture = () => sheet.evaluate((el: HTMLCanvasElement) => el.toDataURL());
  const third = await picture();
  await set(demo.getByLabel('Projection', { exact: true }), 'first');
  expect(await picture()).not.toBe(third);
  await expect(demo.locator('.caption')).toContainText('First angle');
  await demo.getByRole('button', { name: 'Wedge' }).click();
  await drawn(page);
  await expect(read('size')).toHaveText('55 × 36 × 28 mm');
});

test('drawing-cuts: the hidden pieces come face by face', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'drawing', 'drawing-cuts');
  await expect(read('length')).toHaveText('40 mm');
  const steps = demo.getByRole('slider', { name: 'Step' });
  await steps.fill('0');
  await drawn(page);
  const whole = await snapshot(demo);
  await expect(read('visible')).toHaveText('?');
  await steps.fill('7');
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(whole);
  const visible = number(await read('visible').textContent());
  expect(visible).toBeGreaterThan(20);
  expect(visible).toBeLessThan(80);
  // The first edge lies in front of everything.
  await set(demo.getByRole('slider', { name: 'Edge' }), '1');
  await expect(read('faces')).toHaveText('0');
});
