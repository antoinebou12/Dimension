import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ wear: 'wear', 'wear-space': 'wear', 'wear-energy': 'wear' });

/** The numbers of all given fields at one moment. */
async function volumes(demo: Locator, read: (name: string) => Locator, names: string[]) {
  await demo.getByRole('button', { name: 'Pause' }).click();
  const all = [];
  for (const name of names) all.push(number(await read(name).textContent()));
  await demo.getByRole('button', { name: 'Resume' }).click();
  return all;
}

test("wear: both bodies follow Archard's law, and nothing gets lost", async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wear', 'wear');
  await set(demo.getByLabel('Hardness of the block'), '200');
  await set(demo.getByLabel('Hardness of the plate'), '800');
  await expect.poll(async () => number(await read('way').textContent())).toBeGreaterThan(5);
  const [block, plate, stuck, dust] = await volumes(demo, read, ['block', 'plate', 'stuck', 'dust']);
  expect(block / plate).toBeGreaterThan(3.9);
  expect(block / plate).toBeLessThan(4.1);
  expect(Math.abs(block + plate - stuck - dust)).toBeLessThan(0.02 * block);
  // 0.001 × 10 N × way / 200 N/mm².
  const way = 1000 * number(await read('way').textContent());
  expect(Math.abs(block / ((0.001 * 10 * way) / 200) - 1)).toBeLessThan(0.1);
});

test('wear: without a share that sticks, everything becomes dust', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wear', 'wear');
  await set(demo.getByLabel('Share that sticks'), '0');
  await expect.poll(async () => number(await read('dust').textContent())).toBeGreaterThan(0.1);
  await expect(read('stuck')).toHaveText('0 mm³');
});

test('wear-space: a soft block leaves more on the plate', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wear', 'wear-space');
  const share = async (hardness: string) => {
    await set(demo.getByLabel('Hardness of the block'), hardness);
    await demo.getByRole('button', { name: 'New surfaces' }).click();
    await expect.poll(async () => number(await read('onPlate').textContent())).toBeGreaterThan(0.05);
    const [plate, block] = await volumes(demo, read, ['onPlate', 'onBlock']);
    return plate / block;
  };
  expect(await share('100')).toBeGreaterThan(2 * (await share('900')));
});

test('wear-space: a block in the air does not rub', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wear', 'wear-space');
  await demo.getByLabel('Lift the block').click();
  const before = await read('block').textContent();
  await page.waitForTimeout(400);
  await expect(read('block')).toHaveText(before!);
});

test('wear-energy: only the energy law cares about friction', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'wear', 'wear-energy');
  const lost = () => volumes(demo, read, ['archard', 'smoothLost', 'grippyLost', 'smoothWork', 'grippyWork']);
  await set(demo.getByLabel('Friction of the smooth stripe'), '0.2');
  await set(demo.getByLabel('Friction of the grippy stripe'), '0.8');
  await expect.poll(async () => number(await read('archard').textContent())).toBeGreaterThan(0.5);
  const [archard, smooth, grippy, less, more] = await lost();
  expect(Math.abs(smooth / archard - 0.5)).toBeLessThan(0.01);
  expect(Math.abs(grippy / archard - 2)).toBeLessThan(0.03);
  expect(Math.abs(more / less - 4)).toBeLessThan(0.04);
  // At the friction where the constants were chosen, both laws agree.
  await set(demo.getByLabel('Friction of the grippy stripe'), '0.4');
  await expect.poll(async () => number(await read('archard').textContent())).toBeGreaterThan(0.5);
  const [again, , same] = await lost();
  expect(Math.abs(same / again - 1)).toBeLessThan(0.01);
});
