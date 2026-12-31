import { test, expect } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  'covector-fluids': 'covector-fluids',
  kelvinlets: 'kelvinlets',
  'burning-wood': 'burning-wood',
  'burning-wood-3d': 'burning-wood',
  'burning-wood-beam': 'burning-wood',
  lightning: 'lightning',
  'lightning-growth': 'lightning',
  'lightning-hits': 'lightning',
  wildfire: 'wildfire',
  'wildfire-speed': 'wildfire',
  weather: 'weather',
  'weather-bubble': 'weather',
});

test('humid air forms droplets closer to the ground', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'weather', 'weather-bubble');
  const base = number(await read('base').textContent());
  await set(demo.getByRole('slider', { name: 'Humidity' }), '90');
  expect(number(await read('base').textContent())).toBeLessThan(base);
});

test('a single step extends the paused bolt by one piece', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'lightning', 'lightning-growth');
  const step = demo.getByRole('button', { name: 'One more piece' });
  await step.click();
  await drawn(page);
  const pieces = number(await read('pieces').textContent());
  await step.click();
  await expect(read('pieces')).toHaveText(String(pieces + 1));
});

test('the furnace chars both beams', async ({ page }) => {
  const { read } = await openDemo(page, 'burning-wood', 'burning-wood-beam');
  for (const value of ['kept', 'brushed']) {
    await expect.poll(async () => number(await read(value).textContent()), { timeout: 15000 }).toBeGreaterThan(1);
  }
});

test('the uphill fire with wind finishes ahead of the calm flat strip', async ({ page }) => {
  const { read } = await openDemo(page, 'wildfire', 'wildfire-speed');
  await expect.poll(async () => number(await read('both').textContent()), { timeout: 20000 }).toBeGreaterThan(0);
  await expect(read('calm')).toHaveText('running');
});

test('the two puffs start together and stay finite for the full run', async ({ page }) => {
  test.setTimeout(60000);
  const { demo, read } = await openDemo(page, 'covector-fluids');
  await demo.getByText('Pause', { exact: true }).click();
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('time')).toHaveText('0.00 s');
  expect(await read('ordinary').textContent()).toBe(await read('covector').textContent());
  await demo.getByText('Pause', { exact: true }).click();
  await expect(read('time')).toHaveText('8.00 s', { timeout: 45000 });
  expect(number(await read('gap').textContent())).toBeGreaterThan(0);
  const before = await snapshot(demo);
  await demo.getByRole('checkbox', { name: 'Show dye difference on the right' }).check();
  expect(await snapshot(demo)).not.toBe(before);
  for (const speed of ['ordinary', 'covector']) {
    const v = number(await read(speed).textContent());
    expect(v).toBeGreaterThan(0);
    expect(v).toBeLessThan(1);
  }
});

test('the brush center moves under a grab and stays fixed under twist and pinch', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'kelvinlets');
  expect(number(await read('middle').textContent())).toBeGreaterThan(0.4);
  for (const name of ['Twist', 'Pinch']) {
    await demo.getByRole('button', { name }).click();
    await expect(read('middle')).toHaveText('0.000');
  }
  await demo.getByRole('button', { name: 'Grab' }).click();
  await demo.getByRole('button', { name: 'Reset' }).click();
  await expect(read('middle')).toHaveText('0.000');
});

test('changing the fire scene removes the glass cover and starts a new fire', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'burning-wood');
  const glass = demo.getByRole('checkbox', { name: 'Glass box' });
  await glass.check();
  await demo.getByRole('button', { name: 'Boards' }).click();
  await expect(glass).not.toBeChecked();
  await expect.poll(async () => number(await read('hottest').textContent()), { timeout: 15000 }).toBeGreaterThan(100);
});

test('weather presets change the wind and ground heating', async ({ page }) => {
  const { demo } = await openDemo(page, 'weather');
  await demo.getByRole('button', { name: 'Mountain' }).click();
  await expect(demo.getByRole('slider', { name: 'Wind' })).toHaveValue('14');
  await demo.getByRole('button', { name: 'Fog' }).click();
  await expect(demo.getByRole('slider', { name: 'Sun' })).toHaveValue('-100');
  await demo.getByRole('button', { name: 'Storm' }).click();
  await expect(demo.getByRole('slider', { name: 'Sun' })).toHaveValue('500');
});

test('3D timber keeps burning after ignition and the paused camera orbits independently', async ({ page }) => {
  test.setTimeout(60000);
  const { demo, read } = await openDemo(page, 'burning-wood', 'burning-wood-3d');
  await expect.poll(async () => number(await read('time').textContent()), { timeout: 40000 }).toBeGreaterThan(3.2);
  await demo.getByRole('checkbox', { name: 'Pause' }).check();
  await drawn(page);
  expect(number(await read('char').textContent())).toBeGreaterThan(0);
  expect(number(await read('power').textContent())).toBeGreaterThan(0);
  const mass = await read('mass').innerText();
  const time = await read('time').innerText();
  const before = await snapshot(demo);
  await demo.locator('canvas').press('ArrowRight');
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
  await expect(read('time')).toHaveText(time);
  await expect(read('mass')).toHaveText(mass);
  await demo.getByRole('button', { name: 'Reset view' }).click();
  await drawn(page);
  expect(await snapshot(demo)).toBe(before);
  await set(demo.getByRole('slider', { name: 'Layers' }), '1');
  await expect(read('mass')).toHaveText('1.78 kg');
  await expect(read('char')).toHaveText('0 g');
  await set(demo.getByRole('slider', { name: 'Burner position' }), '12');
  await set(demo.getByRole('slider', { name: 'Crosswind' }), '-8');
  await demo.getByRole('button', { name: 'Light for 3 seconds' }).click();
  await expect.poll(async () => number(await read('time').textContent())).toBeGreaterThan(0);
});
