import { test, expect, type Locator, type Page } from '@playwright/test';
import { demos, drawn, number, openDemo, set } from '../pages';

demos({
  'any-angle': 'any-angle',
  'any-angle-rules': 'any-angle',
  'any-angle-race': 'any-angle',
  'jump-points': 'jump-points',
  'jump-points-compare': 'jump-points',
  'road-maps': 'road-maps',
  'road-maps-prepare': 'road-maps',
  'informed-trees': 'informed-trees',
  'informed-trees-race': 'informed-trees',
  'spanning-tree': 'spanning-tree',
  'spanning-tree-maze': 'spanning-tree',
  'max-flow': 'max-flow',
  'max-flow-cut': 'max-flow',
  components: 'components',
  'components-plan': 'components',
  communities: 'communities',
  'communities-test': 'communities',
});

const pick = async (page: Page, demo: Locator, name: string) => {
  await demo.getByRole('button', { name, exact: true }).click();
  await drawn(page);
};

/** Paints from one place of the picture to another one, both as shares of its size. */
const paint = async (page: Page, canvas: Locator, from: [number, number], to: [number, number]) => {
  const box = (await canvas.boundingBox())!;
  await page.mouse.move(box.x + from[0] * box.width, box.y + from[1] * box.height);
  await page.mouse.down();
  await page.mouse.move(box.x + to[0] * box.width, box.y + to[1] * box.height, { steps: 25 });
  await page.mouse.up();
  await drawn(page);
};

test('any-angle: both searches with ellipses find the shortest way, and rocks suit the nested ones', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'any-angle');
  const search = async (name: string) => {
    await pick(page, demo, name);
    return [number(await read('length').textContent()), number(await read('reads').textContent())];
  };
  for (const map of ['trap', 'rocks', 'walls', 'open']) {
    await set(demo.getByRole('combobox', { name: 'Map' }), map);
    const [grid] = await search('A* on the grid');
    const [theta] = await search('Theta*');
    const [zeta, one] = await search('Zeta*: one ellipse');
    const [nested, many] = await search('Nested ellipses');
    expect(nested).toBe(zeta);
    expect(zeta).toBeLessThanOrEqual(theta);
    expect(theta).toBeLessThan(grid);
    if (map === 'rocks') expect(many).toBeLessThan(one / 2);
  }
});

test('any-angle: a painted wall makes the way longer', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'any-angle');
  await set(demo.getByRole('combobox', { name: 'Map' }), 'open');
  const before = number(await read('length').textContent());
  await paint(page, demo.locator('canvas'), [0.5, 0.05], [0.5, 0.8]);
  expect(number(await read('length').textContent())).toBeGreaterThan(before + 1);
});

test('any-angle-race: nested ellipses need fewer checks than one large ellipse', async ({ page }) => {
  const { demo } = await openDemo(page, 'any-angle', 'any-angle-race');
  for (const map of ['Rooms with doors', 'Dense rocks']) {
    await pick(page, demo, map);
    await expect(demo).toHaveAttribute('data-done', 'true', { timeout: 60_000 });
    const values = await demo.locator('.chart').nth(1).locator('.bar-value').allTextContents();
    expect(number(values[3])).toBeLessThan(number(values[2]));
    // Both are exact, so none of them is longer than the shortest way.
    const longer = await demo.locator('.chart').nth(2).locator('.bar-value').allTextContents();
    expect(longer.slice(2)).toEqual(['0.0%', '0.0%']);
  }
});

test('jump-points: the same cost with fewer places', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'jump-points');
  for (const map of ['trap', 'rocks', 'walls', 'open']) {
    await set(demo.getByRole('combobox', { name: 'Map' }), map);
    await pick(page, demo, 'A* with single steps');
    const cost = await read('cost').textContent();
    const steps = number(await read('places').textContent());
    await pick(page, demo, 'Jump points');
    expect(await read('cost').textContent()).toBe(cost);
    expect(number(await read('places').textContent())).toBeLessThan(steps);
    expect(number(await read('other').textContent())).toBe(steps);
  }
});

test('road-maps: shortcuts save most of the work, and the time stays the same', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'road-maps');
  for (let country = 0; country < 4; country++) {
    const time = await read('time').textContent();
    const [ahead, both, shortcuts] = await Promise.all(
      ['ahead', 'both', 'shortcuts'].map(async (name) => number(await read(name).textContent())));
    expect(both).toBeLessThan(ahead);
    expect(shortcuts).toBeLessThan(ahead / 3);
    for (const name of ['Dijkstra', 'From both sides', 'With shortcuts']) {
      await pick(page, demo, name);
      expect(await read('time').textContent()).toBe(time);
    }
    await pick(page, demo, 'Another country');
  }
});

test('informed-trees: the way gets shorter and the ellipse smaller', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'informed-trees');
  await set(demo.getByRole('slider', { name: 'Tries in a second' }), '3');
  await expect.poll(async () => number(await read('length').textContent())).toBeGreaterThan(10);
  const [length, area] = [number(await read('length').textContent()), number(await read('area').textContent())];
  await expect.poll(async () => number(await read('tries').textContent()), { timeout: 20_000 }).toBeGreaterThan(1500);
  expect(number(await read('length').textContent())).toBeLessThan(length);
  expect(number(await read('area').textContent())).toBeLessThan(area);
});

test('spanning-tree: Kruskal and Prim build the same net, and it falls into groups', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'spanning-tree');
  const groups = demo.getByRole('slider', { name: 'Cut into groups' });
  await set(groups, '1');
  const cost = await read('cost').textContent();
  await pick(page, demo, 'Prim');
  await set(groups, '1');
  expect(await read('cost').textContent()).toBe(cost);
  await expect(read('groups')).toHaveText('1');
  await set(groups, '3');
  await expect(read('groups')).toHaveText('3');
  expect(number(await read('cost').textContent())).toBeLessThan(number(cost));
});

test('max-flow: only a wider bottleneck helps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'max-flow');
  const pipe = demo.getByRole('combobox', { name: 'Pipe' });
  const width = demo.getByRole('slider', { name: 'Width' });
  const most = async () => {
    expect(await read('most').textContent()).toBe(await read('cut').textContent());
    return number(await read('most').textContent());
  };
  await pipe.selectOption({ label: 'A to D' });
  await set(width, '12');
  expect(await most()).toBe(16);
  await pipe.selectOption({ label: 'F to Drain' });
  await set(width, '3');
  expect(await most()).toBe(17);
});

test('max-flow-cut: a border that costs something makes the object whole, and a hint removes the house', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'max-flow', 'max-flow-cut');
  const cost = demo.getByRole('slider', { name: 'Cost of a border' });
  const size = async () => number(await read('size').textContent());
  const border = number(await read('border').textContent());
  await set(cost, '0');
  await expect.poll(async () => number(await read('border').textContent())).toBeGreaterThan(3 * border);
  await set(cost, '2');
  await expect.poll(async () => number(await read('border').textContent())).toBe(border);
  const before = await size();
  await set(demo.getByRole('combobox', { name: 'Paint' }), '2');
  await paint(page, demo.locator('canvas').first(), [0.38, 0.73], [0.52, 0.73]);
  await expect.poll(size).toBeLessThan(before - 80);
});

test('components: one more street joins the whole town', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'components');
  await expect(read('groups')).toHaveText('4');
  await expect(read('round')).toHaveText('no');
  await demo.getByRole('button', { name: 'Add this street' }).click();
  await drawn(page);
  await expect(read('groups')).toHaveText('1');
  await expect(read('round')).toHaveText('yes');
  await expect(demo.getByRole('button', { name: 'Remove this street' })).toBeVisible();
});

test('components-plan: a task can use up its time, but not more, and a circle has no plan', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'components', 'components-plan');
  const days = demo.getByRole('slider', { name: 'Days' });
  await expect(read('end')).toHaveText('33 days');
  await expect(read('slack')).toHaveText('6 days');
  await set(days, '9');
  await expect(read('end')).toHaveText('33 days');
  await expect(read('slack')).toHaveText('not at all');
  await set(days, '10');
  await expect(read('end')).toHaveText('34 days');
  await demo.getByRole('checkbox', { name: 'The roof waits for the paint' }).check();
  await expect(read('end')).toHaveText('never');
  await expect(demo.locator('.caption')).toContainText('Roof');
});

test('communities: the karate club has four groups', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'communities');
  await set(demo.getByRole('slider', { name: 'How fine' }), '1');
  await expect(read('groups')).toHaveText('4');
  expect(number(await read('score').textContent())).toBeCloseTo(0.419, 3);
  await set(demo.getByRole('slider', { name: 'How fine' }), '2.5');
  expect(number(await read('groups').textContent())).toBeGreaterThan(4);
});

test('communities-test: clear groups are found, and also some that are not there', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'communities', 'communities-test');
  const outside = demo.getByRole('slider', { name: 'Friends in other groups' });
  await set(outside, '5');
  await expect(read('right')).toHaveText('100%');
  await expect(read('found')).toHaveText('4');
  await set(outside, '75');
  expect(number(await read('right').textContent())).toBeLessThan(70);
  expect(number(await read('score').textContent())).toBeGreaterThan(number(await read('truth').textContent()) + 0.1);
});
