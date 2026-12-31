import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  'ik-compare': 'ik-compare', 'ik-compare-all': 'ik-compare',
  'forward-kinematics': 'forward-kinematics', 'dh-link': 'forward-kinematics',
  workspace: 'workspace', 'workspace-flat': 'workspace',
  manipulability: 'manipulability', 'manipulability-line': 'manipulability',
  redundancy: 'redundancy',
  'parallel-robot': 'parallel-robot', 'parallel-forward': 'parallel-robot',
});

/** Drags from one point of a canvas to another, both as shares of its size. */
async function drag(canvas: Locator, from: [number, number], to: [number, number]) {
  await canvas.scrollIntoViewIfNeeded();
  const box = (await canvas.boundingBox())!;
  const { mouse } = canvas.page();
  await mouse.move(box.x + from[0] * box.width, box.y + from[1] * box.height);
  await mouse.down();
  await mouse.move(box.x + to[0] * box.width, box.y + to[1] * box.height, { steps: 5 });
  await mouse.up();
}

test('ik-compare: two methods from the address follow one target, and one drag moves both', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ik-compare', 'ik-compare', '#ccd,jacobian');
  await expect(read('name-a')).toHaveText('CCD');
  await expect(read('name-b')).toHaveText('Jacobian');
  await set(demo.getByLabel('Arm', { exact: true }), 'flat');
  // The Jacobian shares the motion between the joints, and CCD does not.
  await expect.poll(async () => number(await read('jolt-a').textContent())).toBeGreaterThan(1.3 * number(await read('jolt-b').textContent()));
  await expect(read('mean-a')).toContainText('mm');

  await set(demo.getByLabel('Target', { exact: true }), 'hold');
  const pictures = () => Promise.all([0, 1].map((i) => demo.locator('canvas').nth(i).evaluate((el: HTMLCanvasElement) => el.toDataURL())));
  // Another arm puts the target into the middle of its way, a little above the middle of the picture.
  for (const arm of ['snake', 'flat']) await set(demo.getByLabel('Arm', { exact: true }), arm);
  await page.waitForTimeout(500);
  const before = await pictures();
  const right = demo.locator('canvas').nth(1);
  await drag(right, [0.56, 0.43], [0.72, 0.25]);
  await drawn(page);
  const after = await pictures();
  expect(after[0]).not.toBe(before[0]);
  expect(after[1]).not.toBe(before[1]);

  await demo.getByRole('button', { name: 'Over each other' }).click();
  await expect(right).toBeHidden();
  await demo.getByLabel('Blue arm', { exact: true }).selectOption('jacobian');
  await expect(demo.locator('.caption').first()).toContainText('exactly the same');
  expect(new URL(page.url()).hash).toBe('#jacobian,jacobian');
});

test('ik-compare-all: every method gets all targets', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ik-compare', 'ik-compare-all');
  await expect(demo.locator('.caption')).toContainText('can reach all 200 targets', { timeout: 60_000 });
  for (const method of ['fabrik', 'fabrik-sqp', 'ccd', 'jacobian', 'halley', 'hessian']) {
    expect(number(await read(`arrived-${method}`).textContent()), method).toBeGreaterThan(30);
    expect(number(await read(`time-${method}`).textContent()), method).toBeGreaterThan(0);
  }
  await demo.getByRole('button', { name: 'Halley' }).click();
  await expect(demo.locator('.caption')).toContainText('Halley got to');
});

test('forward-kinematics: both ways end at the same hand', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'forward-kinematics');
  for (const arm of ['puma', 'ur5', 'scara']) {
    await set(demo.getByLabel('Arm', { exact: true }), arm);
    expect(Number((await read('difference').textContent())!.replace('−', '-'))).toBeLessThan(1e-12);
  }
  await set(demo.getByLabel('Arm', { exact: true }), 'flat');
  for (const joint of ['Joint 1', 'Joint 2']) await set(demo.getByRole('slider', { name: joint, exact: true }), '0');
  await expect(read('hand')).toHaveText('0.850, 0.000, 0.000 m');
  await demo.getByRole('button', { name: 'Around fixed axes' }).click();
  await demo.getByRole('slider', { name: 'Joint', exact: true }).press('End');
  await expect(demo.locator('.caption')).toContainText('Now the arm has its pose');
  await expect(read('hand')).toHaveText('0.850, 0.000, 0.000 m');
});

test('workspace: a wrist that bends farther points everywhere in more places', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'workspace');
  const share = async (bend: string) => {
    await set(demo.getByRole('slider', { name: /^The wrist bends/ }), bend);
    await expect(read('poses')).toHaveText('1,500,000', { timeout: 90_000 });
    return number(await read('best').textContent());
  };
  const [stiff, free] = [await share('30'), await share('180')];
  expect(stiff).toBeLessThan(5);
  expect(free).toBeGreaterThan(20);
});

test('workspace-flat: the hand is free only inside of its ring', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'workspace', 'workspace-flat');
  await demo.getByLabel('Turn the hand').uncheck();
  await expect(read('range')).not.toHaveText('all 360°');
  // A short hand is free almost everywhere.
  await set(demo.getByRole('slider', { name: /^Hand/ }), '0.1');
  await expect(read('range')).toHaveText('all 360°');
  await expect(demo.locator('.caption')).toContainText('from every direction');
});

test('manipulability: the ellipsoid gets flat when the arm is straight', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'manipulability');
  const before = number(await read('measure').textContent());
  await demo.locator('canvas').nth(1).evaluate((el) => el.scrollIntoView({ block: 'center' }));
  // To the right end of the map, farther than the arm can reach.
  await drag(demo.locator('canvas').nth(1), [0.5, 0.5], [0.99, 0.35]);
  await expect.poll(async () => number(await read('measure').textContent())).toBeLessThan(0.2 * before);
  await expect(demo.locator('.caption')).toContainText('singular pose');
  await demo.getByRole('button', { name: 'Force' }).click();
  await expect(demo.locator('.caption')).toContainText('large load');
});

test('manipulability-line: damping takes the haste out of the joints', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'manipulability', 'manipulability-line');
  const value = async (name: string) => number(await read(name).textContent());
  // 1.1 m in 2.4 s, 2 cm beside the axis: v / r is 23 rad/s.
  expect(await value('speed-none')).toBeCloseTo(23, 0);
  expect(await value('speed-always')).toBeLessThan(0.4 * (await value('speed-none')));
  expect(await value('error-always')).toBeGreaterThan(await value('error-none'));
  await set(demo.getByRole('slider', { name: /^Distance from the axis/ }), '20');
  expect(await value('speed-none')).toBeLessThan(4);
});

test('redundancy: the elbow moves and the hand stays', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'redundancy');
  const first = number(await read('angle').textContent());
  await expect.poll(async () => Math.abs(number(await read('angle').textContent()) - first), { timeout: 10_000 }).toBeGreaterThan(25);
  const error = (await read('error').textContent())!;
  expect(error === 'less than 0.1 mm' || number(error) < 3, error).toBe(true);
  await demo.getByRole('button', { name: 'Make room for a ball' }).click();
  await expect(read('room')).toContainText('mm');
});

test('parallel-robot: legs that are too short or too long are marked', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'parallel-robot');
  await demo.getByRole('button', { name: 'Back to the middle' }).click();
  await drawn(page);
  const lengths = await Promise.all([1, 2, 3, 4, 5, 6].map((i) => read(`leg-${i}`).textContent()));
  expect(new Set(lengths).size).toBe(1);
  await set(demo.getByRole('slider', { name: 'z', exact: true }), '1.3');
  await set(demo.getByRole('slider', { name: 'x', exact: true }), '0.4');
  await expect(demo.locator('.caption')).toContainText('out of reach');
});

test('parallel-forward: six lengths fit several poses', async ({ page }) => {
  const { demo } = await openDemo(page, 'parallel-robot', 'parallel-forward');
  await demo.getByRole('slider', { name: /^Round/ }).press('End');
  await expect(demo.locator('.caption').first()).toContainText('All legs fit');
  const before = await snapshot(demo);
  await demo.getByRole('button', { name: 'Find all poses' }).click();
  await expect(demo.locator('.caption').last()).toContainText('different poses fit', { timeout: 60_000 });
  const poses = demo.locator('.pose-grid button');
  expect(await poses.count()).toBeGreaterThanOrEqual(4);
  await poses.filter({ hasText: 'below the ground' }).first().click();
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
});
