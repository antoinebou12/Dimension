import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  morton: 'morton',
  'morton-search': 'morton',
  quadtree: 'quadtree',
  'quadtree-crowd': 'quadtree',
  sorting: 'sorting',
  'sorting-speed': 'sorting',
  'balanced-tree': 'balanced-tree',
  'bloom-filter': 'bloom-filter',
  'balanced-tree-size': 'balanced-tree',
  'b-tree': 'b-tree',
  'b-tree-disk': 'b-tree',
  'hash-table': 'hash-table',
  'hash-table-avalanche': 'hash-table',
  cache: 'cache',
  'cache-speed': 'cache',
  'compression-huffman': 'compression',
  'compression-lz77': 'compression',
  'compression-compare': 'compression',
  'string-search': 'string-search',
  'string-search-tables': 'string-search',
});

/** Moves the slider of a player to its last step. */
async function finish(demo: Locator) {
  const slider = demo.locator('.player input[type=range]');
  await set(slider, (await slider.getAttribute('max'))!);
}

const press = async (demo: Locator, name: string) => {
  await demo.getByRole('button', { name, exact: true }).click();
  await drawn(demo.page());
};

/** The number in a text like `1 180 bytes`, with thin spaces between the thousands. */
const whole = (text: string | null) => number((text ?? '').replaceAll('\u202f', ''));

test('morton: only the Hilbert curve never jumps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'morton');
  for (const [name, longest] of [['Row by row', 7.1], ['Z-order (Morton)', 7.1], ['Hilbert', 1]] as const) {
    await demo.getByRole('button', { name }).click();
    expect(number(await read('far').textContent())).toBe(longest);
  }
});

test('morton-search: a curve reads fewer blocks for a square, and more for a flat one', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'morton', 'morton-search');
  const blocks = async (curve: string) => number(await read(`${curve}-blocks`).textContent());
  expect(await blocks('rows')).toBe(16);
  expect(await blocks('morton')).toBeLessThanOrEqual(9);
  expect(await blocks('hilbert')).toBe(await blocks('morton'));
  await set(demo.getByLabel('Width'), '32');
  await set(demo.getByLabel('Height'), '1');
  expect(await blocks('rows')).toBe(1);
  expect(await blocks('morton')).toBeGreaterThan(3);
});

test('quadtree: a search tests few points, and a full cell splits', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'quadtree');
  await finish(demo);
  expect(number(await read('found').textContent())).toBeGreaterThan(5);
  expect(number(await read('tests').textContent())).toBeLessThan(80);
  await press(demo, 'Nearest point');
  await finish(demo);
  await expect(read('found')).toHaveText('1');
  expect(number(await read('tests').textContent())).toBeLessThan(30);
  await press(demo, 'Remove all points');
  await expect(read('cells')).toHaveText('1');
  const canvas = demo.locator('canvas').first();
  const { width, height } = (await canvas.boundingBox())!;
  for (let i = 0; i < 5; i++) await canvas.click({ position: { x: width * (0.3 + 0.1 * i), y: height * 0.4 } });
  await drawn(page);
  expect(number(await read('cells').textContent())).toBeGreaterThanOrEqual(4);
  await expect(demo.locator('.caption')).toContainText('so it split into four');
});

test('quadtree-crowd: the trees find the same pairs with a small part of the tests', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'quadtree', 'quadtree-crowd');
  const tests = async (way: string) => {
    await press(demo, way);
    return whole(await read('tests').textContent());
  };
  const [all, tree, loose] = [await tests('All pairs'), await tests('Quadtree'), await tests('Loose quadtree')];
  expect(tree).toBeLessThan(all / 5);
  expect(loose).toBeLessThan(tree);
  expect(whole(await read('pairs').textContent())).toBeGreaterThan(20);
});

test('sorting: insertion sort is fast for sorted bars and slow for reversed ones', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'sorting');
  const steps = async (method: string) =>
    number(await read(`${method}-compared`).textContent()) + number(await read(`${method}-moved`).textContent());
  await press(demo, 'Sorted');
  await finish(demo);
  expect(await steps('insertion')).toBe(39);
  expect(await steps('merge')).toBe(39);
  expect(await steps('heap')).toBeGreaterThan(300);
  await press(demo, 'Reversed');
  await finish(demo);
  for (const method of ['heap', 'merge', 'quick', 'radix']) {
    expect(await steps(method)).toBeLessThan(0.5 * (await steps('insertion')));
  }
  await expect(read('radix-compared')).toHaveText('0');
});

test('sorting-speed: measures a time for every algorithm', async ({ page }) => {
  const { read } = await openDemo(page, 'sorting', 'sorting-speed');
  for (const name of ['quick', 'radix', 'slowest']) await expect(read(name)).toHaveText(/ ms$/, { timeout: 60_000 });
});

test('balanced-tree: sorted numbers make a line only without rotations', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'balanced-tree');
  await finish(demo);
  await expect(read('keys')).toHaveText('10');
  await expect(read('avl')).toHaveText('4');
  await expect(read('plain')).toHaveText('10');
  await press(demo, 'Find');
  await expect(demo.locator('.caption')).toContainText('It is not there');
  // The page says that 55 needs a double rotation.
  await press(demo, 'Insert');
  await expect(demo.locator('.caption')).toContainText('The high part is in the middle, so 80 turns first');
  await finish(demo);
  await expect(read('keys')).toHaveText('11');
  await expect(read('avl')).toHaveText('4');
  await press(demo, 'Remove');
  await finish(demo);
  await expect(read('keys')).toHaveText('10');
});

test('balanced-tree-size: the height stays near the logarithm for any order', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'balanced-tree', 'balanced-tree-size');
  const value = async (name: string) => number(await read(name).textContent());
  expect(await value('low')).toBeLessThanOrEqual(await value('bound'));
  expect(await value('high')).toBeGreaterThan(await value('low'));
  await press(demo, 'Sorted');
  expect(await value('high')).toBe(300);
  expect(await value('low')).toBe(9);
});

test('b-tree: a search reads one page per level, and pages join again', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'b-tree');
  await finish(demo);
  await expect(read('keys')).toHaveText('20');
  await expect(read('levels')).toHaveText('3');
  await press(demo, 'Find');
  await expect(read('read')).toHaveText('3');
  await expect(demo.locator('.caption')).toContainText('62 is not there');
  await press(demo, 'Find all in between');
  await expect(demo.locator('.caption')).toContainText('It finds 5 keys');
  const pages = number(await read('pages').textContent());
  for (const key of [64, 70, 68, 59, 76, 83]) {
    await demo.getByLabel('Number', { exact: true }).fill(String(key));
    await press(demo, 'Remove');
  }
  await expect(read('keys')).toHaveText('14');
  expect(number(await read('pages').textContent())).toBeLessThan(pages);
});

test('b-tree-disk: three pages are enough for a million keys', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'b-tree', 'b-tree-disk');
  await expect.poll(async () => whole(await read('keys').textContent()), { timeout: 80_000 }).toBeGreaterThan(1e6);
  await expect(read('pages')).toHaveText('3.0');
  expect(number(await read('binary').textContent())).toBeGreaterThan(13);
  await press(demo, 'Root');
  await expect(demo.locator('.caption')).toContainText('Byte 0 is 1, so this is a page with signposts');
});

test('hash-table: no key is far from home with the Robin Hood rule', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hash-table');
  await finish(demo);
  expect(number(await read('robin').textContent())).toBeLessThanOrEqual(3);
  expect(number(await read('linear').textContent())).toBeGreaterThanOrEqual(10);
  await demo.getByLabel('Number', { exact: true }).fill('17');
  await press(demo, 'Find');
  await expect(demo.locator('.caption')).toContainText('17 is there');
  await press(demo, 'Remove');
  await press(demo, 'Find');
  await expect(demo.locator('.caption')).toContainText('17 is not there');
});

test('bloom-filter: answers maybe or surely not', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'bloom-filter');
  const say = demo.locator('.caption');
  const asked = demo.getByLabel('Is this word in the set?');
  await expect(say).toContainText('it really is in the set');
  await asked.fill('kiwi');
  await expect(say).toContainText('surely not in the set');
  await asked.fill('celery');
  await expect(say).toContainText('false alarm');
  const [measured, formula] = [number(await read('measured').textContent()), number(await read('formula').textContent())];
  expect(measured / formula).toBeGreaterThan(0.6);
  expect(measured / formula).toBeLessThan(1.6);
});

test('hash-table-avalanche: a high bit changes little if the hash only multiplies', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'hash-table', 'hash-table-avalanche');
  await set(demo.getByLabel(/Change bit/), '31');
  expect(number(await read('multiply').textContent())).toBeLessThan(24);
  expect(number(await read('mix').textContent())).toBeGreaterThan(20);
});

test('cache: columns miss at every read, rows at every eighth', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cache');
  const misses = async (loop: string) => {
    await press(demo, loop);
    await finish(demo);
    return number(await read('misses').textContent());
  };
  expect(await misses('Rows')).toBe(32);
  expect(await misses('Columns')).toBe(256);
  expect(await misses('Product')).toBe(234);
  expect(await misses('Product, better order')).toBe(80);
  await set(demo.getByLabel('Cache', { exact: true }), '1');
  await expect(read('misses')).toHaveText('262');
});

test('cache-speed: simulates and measures each loop', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'cache', 'cache-speed');
  for (const [name, misses] of [['Linked list or array', '100 % / 13 %'], ['Rows or columns', '13 % / 100 %']]) {
    await press(demo, name);
    await expect(read('misses')).toHaveText(misses, { timeout: 60_000 });
    await expect(read('ratio')).toHaveText(/ times$/);
  }
});

test('compression-huffman: the size is close to the entropy', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'compression', 'compression-huffman');
  await expect(read('before')).toHaveText('272 bits');
  await expect(read('after')).toHaveText('104 bits');
  await expect(read('limit')).toHaveText('102.7 bits');
  // With shares 1/2, 1/4, 1/8 and 1/8, the codes reach the limit.
  await demo.getByLabel('Text', { exact: true }).fill('aaaabbcd');
  await expect(read('after')).toHaveText('14 bits');
  await expect(read('limit')).toHaveText('14 bits');
  await expect(demo.locator('.codes li').first()).toHaveText('a4 ×0');
  for (const text of ['zzzz', '']) await demo.getByLabel('Text', { exact: true }).fill(text);
  await expect(demo.locator('.caption')).toHaveText('Type a text.');
});

test('compression-lz77: copies repeated words, and shows where from', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'compression', 'compression-lz77');
  await finish(demo);
  await expect(demo.locator('.caption')).toContainText('Go back');
  expect(number(await read('copies').textContent())).toBeGreaterThan(5);
  const before = await snapshot(demo);
  const canvas = demo.locator('canvas');
  await canvas.hover({ position: { x: 14 * 20, y: 18 } });
  await drawn(page);
  expect(await snapshot(demo)).not.toBe(before);
  await press(demo, 'One letter');
  await expect(read('size')).toHaveText('60 → 6 bytes');
  await press(demo, 'No repeats');
  await expect(read('copies')).toHaveText('0');
});

test('compression-compare: each file has its best coder, and random bytes have none', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'compression', 'compression-compare');
  const sizes = async () => (await demo.locator('.bar-value').allTextContents()).map(whole);
  for (const [name, best] of [
    ['English text', 'DEFLATE'], ['This web page', 'DEFLATE'], ['Simple picture', 'DEFLATE'],
    ['Repeated pattern', 'DEFLATE'], ['Two letters', 'Huffman'],
  ]) {
    await press(demo, name);
    await expect(read('best')).toContainText(best);
    await expect(read('back')).toHaveText('all the same');
  }
  await press(demo, 'Random bytes');
  const [before, ...after] = await sizes();
  for (const size of after) expect(size).toBeGreaterThan(before);
  await press(demo, 'Damage one byte in each file');
  await expect(demo.locator('.caption').last()).toContainText(/DEFLATE: error/);
});

test('string-search: Horspool skips most letters, and all find the same place', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'string-search');
  const compared: number[] = [];
  for (const name of ['Try every place', 'Knuth-Morris-Pratt', 'Horspool', 'Rabin-Karp']) {
    await demo.locator('.example-selector').getByRole('button', { name }).click();
    await finish(demo);
    await expect(read('place')).toHaveText('74');
    compared.push(number(await read('compared').textContent()));
  }
  expect(compared[2]).toBeLessThan(0.3 * compared[0]);
  await set(demo.getByLabel('Text', { exact: true }), 'worst');
  const [naive, kmp] = (await demo.locator('.bar-value').allTextContents()).map(Number);
  expect(naive).toBeGreaterThan(3 * kmp);
  await demo.getByLabel('Word', { exact: true }).fill('café');
  await demo.getByLabel('Text to search in').fill('un café');
  await finish(demo);
  await expect(read('place')).toHaveText('3');
  await demo.getByLabel('Word', { exact: true }).fill('');
  await expect(demo.locator('.caption')).toHaveText('Type a word.');
});

test('string-search-tables: a long word is easier for Horspool', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'string-search', 'string-search-tables');
  await press(demo, '26 letters');
  await expect(read('naive')).not.toHaveText('–', { timeout: 30_000 });
  await expect(read('long')).not.toHaveText('–');
  expect(number(await read('long').textContent())).toBeLessThan(0.3 * number(await read('short').textContent()));
});
