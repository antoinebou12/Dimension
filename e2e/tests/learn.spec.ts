import { test, expect, type Locator, type Page } from '@playwright/test';

// One page per algorithm. Every demo runs the real engine, so these tests check numbers and not pictures.

/** Demos and the page that shows them. */
const DEMOS = {
  bvh: 'bvh', kdop: 'kdop', sat: 'sat', gjk: 'gjk', contacts: 'contacts', sdf: 'sdf',
  playground: 'playground', solvers: 'solvers', iterations: 'iterations',
  'soft-live': 'soft', soft: 'soft', 'nedo-live': 'nedo', nedo: 'nedo', fluid: 'fluid', ik: 'ik',
  smoothing: 'smoothing', 'smoothing-weights': 'smoothing', remesh: 'remesh', voxels: 'voxels',
  'marching-cell': 'marching-cubes', 'marching-cubes': 'marching-cubes', csg: 'csg',
  'tetrahedra-cube': 'tetrahedra', tetrahedra: 'tetrahedra', 'tetrahedra-quality': 'tetrahedra',
  winding: 'winding', 'winding-rules': 'winding',
  cutting: 'cutting', 'one-cut': 'cutting', 'many-cuts': 'cutting',
  'soft-cut': 'soft-cutting', 'soft-cut-steps': 'soft-cutting',
} as const;
type Demo = keyof typeof DEMOS;
const NAMES = Object.keys(DEMOS) as Demo[];

const problems: string[] = [];

/** Scrolls to a demo and waits until it runs and has written its first numbers. */
async function open(page: Page, name: Demo, hash = '') {
  await page.goto(`/learn/${DEMOS[name]}/${hash}`);
  await expect(page.locator('html')).toHaveAttribute('data-ready', 'true');
  const demo = page.locator(`[data-demo="${name}"]`);
  await demo.scrollIntoViewIfNeeded();
  await expect(demo).toHaveAttribute('data-state', 'ready', { timeout: 30_000 });
  await drawn(page);
  const read = (value: string) => demo.locator(`[data-value="${value}"]`);
  return { demo, read };
}

/** Waits until the demos have drawn what the controls say. They do that once per frame. */
const drawn = (page: Page) =>
  page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))));

/** Moves a slider or picks from a list, and waits for the new numbers. */
async function set(control: Locator, value: string) {
  const list = await control.evaluate((el) => el.tagName === 'SELECT');
  await (list ? control.selectOption(value) : control.fill(value));
  await drawn(control.page());
}

const number = (text: string | null) => Number.parseFloat((text ?? '').replace('−', '-'));

test.beforeEach(({ page }) => {
  problems.length = 0;
  page.on('console', (m) => m.type() === 'error' && problems.push(m.text()));
  page.on('pageerror', (e) => problems.push(e.message));
});

test.afterEach(() => {
  expect(problems).toEqual([]);
});

for (const path of new Set(Object.values(DEMOS))) {
  test(`${path}: the page explains its demos and leads back`, async ({ page }) => {
    await page.goto(`/learn/${path}/`);
    for (const section of await page.locator('section:has([data-demo])').all()) {
      await expect(section.locator('p').first()).not.toBeEmpty();
    }
    for (const link of await page.locator('.neighbors a').all()) {
      const address = new URL((await link.getAttribute('href'))!, page.url());
      expect((await page.request.get(address.href)).status(), address.pathname).toBe(200);
    }
    await page.getByRole('link', { name: 'All demos' }).click();
    await expect(page.getByRole('heading', { level: 1 })).toContainText('Dimension');
  });
}

test('the old address of the page leads to the boxes', async ({ page }) => {
  await page.goto('/learn/');
  await expect(page).toHaveURL(/index\.html#collision$/);
});

for (const name of NAMES) {
  test(`${name}: starts and draws`, async ({ page }) => {
    const { demo } = await open(page, name);
    const canvas = demo.locator('canvas').first();
    await expect(canvas).toBeVisible();
    // A stage that was never drawn has one color only.
    await expect
      .poll(() =>
        canvas.evaluate((el: HTMLCanvasElement) => {
          const { data } = el.getContext('2d')!.getImageData(0, 0, el.width, el.height);
          const seen = new Set<number>();
          for (let i = 0; i < data.length; i += 4 * 97) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
          return seen.size;
        }))
      .toBeGreaterThan(3);
    await expect(demo.locator('.failure')).toHaveCount(0);
  });
}

test('playground: every solver keeps the scene running', async ({ page }) => {
  const { demo, read } = await open(page, 'playground');
  await demo.getByRole('button', { name: 'Pile' }).click();
  for (const solver of ['soft-step', 'xpbd', 'avbd']) {
    await set(demo.getByLabel('Rigid bodies'), solver);
    await expect.poll(async () => number(await read('contacts').textContent())).toBeGreaterThan(5);
  }
});

test('bvh: the tree needs fewer tests than trying every object', async ({ page }) => {
  const { demo, read } = await open(page, 'bvh');
  await set(demo.getByLabel('Objects'), '400');
  await expect(read('all')).toHaveText('400');
  for (const build of ['Median', 'SAH', 'Morton']) {
    await demo.getByRole('button', { name: build }).click();
    expect(number(await read('tests').textContent())).toBeLessThan(200);
  }
});

test('sat: dragging the box away opens a gap', async ({ page }) => {
  const { demo } = await open(page, 'sat');
  const caption = demo.locator('.caption');
  await set(demo.getByRole('slider', { name: 'Axis' }), '16');
  await expect(caption).toContainText('the boxes overlap');
  const stage = (await demo.locator('canvas').first().boundingBox())!;
  const [x, y] = [stage.x + stage.width * 0.67, stage.y + stage.height * 0.4];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 110, y, { steps: 5 });
  await page.mouse.up();
  await expect(caption).toContainText('The boxes are apart');
});

test('gjk: overlap and gap give the right answers', async ({ page }) => {
  const { demo, read } = await open(page, 'gjk');
  await demo.getByRole('button', { name: 'Show an overlap' }).click();
  await expect(read('result')).toContainText('deep');
  expect(number(await read('epa').textContent())).toBeGreaterThan(0);
  await demo.getByRole('button', { name: 'Show a gap' }).click();
  await expect(read('result')).toContainText('apart');
  await expect(read('epa')).toHaveText('0');
});

test('sdf: a sampled grid stays close to the formula', async ({ page }) => {
  const { demo, read } = await open(page, 'sdf');
  const exact = number(await read('ball').textContent());
  await set(demo.getByLabel('Grid'), '6');
  await expect(demo.getByText('64³ samples')).toBeVisible();
  await expect
    .poll(async () => Math.abs(number(await read('ball').textContent()) - exact))
    .toBeLessThan(5);
});

test('solvers: all three start again together', async ({ page }) => {
  const { demo } = await open(page, 'solvers');
  await demo.getByRole('button', { name: 'Pyramid' }).click();
  const errors = demo.locator('[data-value="value"]');
  await expect(errors).toHaveCount(3);
  for (const error of await errors.all()) {
    await expect.poll(async () => number(await error.textContent())).toBeLessThan(40);
  }
});

test('soft: the force that is left shrinks with VBD and NeDO', async ({ page }) => {
  const { demo } = await open(page, 'soft');
  await set(demo.getByRole('slider', { name: 'Iteration' }), '24');
  const left = demo.locator('[data-value="left"]');
  expect(number(await left.nth(0).textContent())).toBeLessThan(5);
  expect(number(await left.nth(2).textContent())).toBeLessThan(5);
});

test('nedo: each stage shows its values', async ({ page }) => {
  const { demo, read } = await open(page, 'nedo');
  const stages = demo.getByRole('group', { name: 'Stage' }).getByRole('button');
  await expect(stages).toHaveCount(4);
  for (const [i, columns] of [9, 32, 32, 3].entries()) {
    await stages.nth(i).click();
    await expect(demo.getByText(`63 vertices × ${columns} values`)).toBeVisible();
  }
  await set(demo.getByRole('slider', { name: 'Iteration' }), '20');
  expect(number(await read('left').textContent())).toBeLessThan(1);
});

test('fluid: water is hardly squeezed', async ({ page }) => {
  const { read } = await open(page, 'fluid');
  await expect(read('count')).toHaveText('1456');
  await page.waitForTimeout(1500);
  expect(number(await read('worst').textContent())).toBeLessThan(15);
});

test('ik: every method reaches the target', async ({ page }) => {
  const { demo, read } = await open(page, 'ik');
  const methods = demo.getByRole('group', { name: 'Method' }).getByRole('button');
  await expect(methods).toHaveCount(6);
  for (const method of await methods.all()) {
    await method.click();
    const name = (await method.textContent())!;
    await expect.poll(async () => number(await read('left').textContent()), { message: name }).toBeLessThan(10);
  }
});

/** Values of a chart with bars, by the name of the row. */
async function bars(demo: Locator, title: string) {
  const rows = demo.getByRole('figure', { name: title }).locator('.bar-row');
  return new Map(await rows.evaluateAll((all) =>
    all.map((row) => [row.children[0].textContent!, row.children[2].textContent!] as const)));
}

test('smoothing: the bumps go away, and only the implicit method survives large steps', async ({ page }) => {
  const { demo } = await open(page, 'smoothing');
  const step = demo.getByRole('slider', { name: 'Step', exact: false }).first();
  await set(step, '0');
  const rough = await bars(demo, 'Bumps');
  await set(step, '12');
  const smooth = await bars(demo, 'Bumps');
  expect(smooth.size).toBe(3);
  for (const [name, value] of smooth) expect(number(value), name).toBeLessThan(0.6 * number(rough.get(name)!));
  await set(demo.getByLabel('Step size'), '4');
  await set(step, '12');
  const large = await bars(demo, 'Bumps');
  expect(large.get('Plain average')).toBe('exploded');
  expect(large.get('Cotangent weights')).toBe('exploded');
  expect(number(large.get('Implicit')!)).toBeLessThan(15);
});

test('smoothing: weights keep a point of a flat sheet in place', async ({ page }) => {
  const { demo, read } = await open(page, 'smoothing-weights');
  expect(number(await read('uniform').textContent())).toBeGreaterThan(0.2);
  const stage = (await demo.locator('canvas').boundingBox())!;
  await page.mouse.move(stage.x + stage.width / 2, stage.y + stage.height / 2);
  await page.mouse.down();
  await page.mouse.move(stage.x + stage.width / 2 - 30, stage.y + stage.height / 2 - 10, { steps: 4 });
  await page.mouse.up();
  await expect(read('cotangent')).toHaveText('0');
});

test('remesh: thin triangles disappear from both models', async ({ page }) => {
  const { demo, read } = await open(page, 'remesh');
  for (const model of ['Duck', 'Box with a hole']) {
    await demo.getByRole('button', { name: model }).click();
    await drawn(page);
    const pass = demo.getByRole('slider', { name: 'Pass' });
    await set(pass, '0');
    expect(number(await read('thin').textContent()), model).toBeGreaterThan(20);
    await set(pass, (await pass.getAttribute('max'))!);
    expect(number(await read('thin').textContent()), model).toBeLessThan(5);
    expect(number(await read('edge').textContent()), model).toBeCloseTo(0.1, 1);
  }
});

test('voxels: the flood leaves the inside, and finer voxels fit better', async ({ page }) => {
  const { demo, read } = await open(page, 'voxels');
  const volume = async (cells: string) => {
    await set(demo.getByLabel('Voxels along the duck'), cells);
    const step = demo.getByRole('slider', { name: 'Step' });
    const last = (await step.getAttribute('max'))!;
    await set(step, '1');
    const shell = number(await read('volume').textContent());
    await set(step, last);
    await expect(demo.locator('.caption')).toContainText('must be inside');
    const solid = number(await read('volume').textContent());
    expect(solid).toBeGreaterThan(shell);
    return solid;
  };
  const [coarse, fine] = [await volume('12'), await volume('40')];
  expect(fine).toBeLessThan(coarse);
  expect(fine).toBeGreaterThan(100);
});

test('marching cubes: a click on a corner switches it', async ({ page }) => {
  const { demo, read } = await open(page, 'marching-cell');
  const slider = demo.getByRole('slider', { name: 'Case' });
  await set(slider, '0');
  await expect(read('triangles')).toHaveText('0');
  await set(slider, '1');
  await expect(read('triangles')).toHaveText('1');
  // The corner in front at the bottom right of the picture.
  const stage = (await demo.locator('canvas').boundingBox())!;
  await page.mouse.click(stage.x + stage.width * 0.588, stage.y + stage.height * 0.96);
  await expect(read('inside')).toHaveText('2');
});

test('marching cubes: every surface is closed', async ({ page }) => {
  const { demo, read } = await open(page, 'marching-cubes');
  for (const source of ['From distances', 'From voxels']) {
    await demo.getByRole('button', { name: source }).click();
    await drawn(page);
    for (const cells of ['6', '21', '48']) {
      await set(demo.getByLabel('Cells along the duck'), cells);
      await expect(read('open')).toHaveText('0');
    }
  }
});

test('tetrahedra: they fill the duck, and a regular one is the best', async ({ page }) => {
  const duck = await open(page, 'tetrahedra');
  await set(duck.demo.getByLabel('Cubes along the duck'), '16');
  expect(Math.abs(number(await duck.read('volume').textContent()) - 100)).toBeLessThan(5);
  const one = await open(page, 'tetrahedra-quality');
  await set(one.demo.getByLabel('Height'), '0.05');
  expect(number(await one.read('ratio').textContent())).toBeLessThan(0.1);
  await one.demo.getByRole('button', { name: 'Make it regular' }).click();
  await expect(one.read('ratio')).toHaveText('1.00');
  await expect(one.read('angle')).toHaveText(/^7[01]°$/);
});

test('winding: every direction gives the same number for a closed mesh', async ({ page }) => {
  const { demo, read } = await open(page, 'winding');
  const angle = demo.getByRole('slider', { name: 'Direction of the ray' });
  for (const [shape, want] of [['Ring', 1], ['Two balls', 2], ['Hollow box', 0], ['Inward ball', -1]] as const) {
    await demo.getByRole('button', { name: shape }).click();
    for (const degrees of ['-170', '-75', '0', '33', '120']) {
      await set(angle, degrees);
      expect(number(await read('number').textContent()), `${shape} ${degrees}`).toBe(want);
      expect(number(await read('average').textContent()), `${shape} ${degrees}`).toBeCloseTo(want, 2);
    }
    await expect(read('inside')).toHaveText(want ? 'inside' : 'outside');
  }
});

test('winding: a hole makes the rays disagree, but not the average', async ({ page }) => {
  const { demo, read } = await open(page, 'winding');
  await demo.getByRole('button', { name: 'Open ball' }).click();
  const angle = demo.getByRole('slider', { name: 'Direction of the ray' });
  await set(angle, '90');
  await expect(read('number')).toHaveText('0 for this ray');
  const average = await read('average').textContent();
  await set(angle, '-90');
  await expect(read('number')).toHaveText('1 for this ray');
  await expect(read('average')).toHaveText(average!);
  expect(number(average)).toBeGreaterThan(0.5);
  expect(number(average)).toBeLessThan(0.9);
});

test('winding: a click picks a point and a drag moves it', async ({ page }) => {
  const { demo, read } = await open(page, 'winding');
  await set(demo.getByRole('slider', { name: 'Crossing' }), '3');
  await expect(read('inside')).toHaveText('inside');
  // The middle of the picture is the hole of the ring.
  const stage = (await demo.locator('canvas').boundingBox())!;
  const [x, y] = [stage.x + stage.width / 2, stage.y + stage.height / 2];
  await page.mouse.click(x, y);
  await expect(read('inside')).toHaveText('outside');
  await expect(read('number')).toHaveText('0');
  await demo.getByRole('button', { name: 'Two balls' }).click();
  await page.mouse.click(x, y);
  await expect(read('number')).toHaveText('2');
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - stage.height * 0.42, { steps: 6 });
  await page.mouse.up();
  await expect(read('number')).toHaveText('0');
});

test('winding: the rules keep different parts', async ({ page }) => {
  const { demo } = await open(page, 'winding-rules');
  const kept = async () => (await demo.locator('[data-value="kept"]').allTextContents()).map(number);
  const [all, positive, odd] = await kept();
  expect(all).toBe(100);
  expect(positive).toBeLessThan(all);
  expect(odd).toBeLessThan(all);
  // More overlap leaves less with the even-odd rule.
  await set(demo.getByLabel('Move the ball on the left'), '0.45');
  expect((await kept())[2]).toBeLessThan(odd);
});

test('csg: the results are closed and their volumes fit together', async ({ page }) => {
  const { demo, read } = await open(page, 'csg');
  for (const shapes of ['ball', 'duck', 'rings']) {
    await set(demo.getByLabel('Shapes', { exact: true }), shapes);
    const [near, far] = [new Map<string, number>(), new Map<string, number>()];
    for (const [move, volumes] of [['0', near], ['1.5', far]] as const) {
      await set(demo.getByLabel('Move the second one'), move);
      for (const [name, value] of await bars(demo, 'Volume')) volumes.set(name, number(value));
      for (const name of ['Union', 'Intersection', 'Difference']) {
        await demo.getByRole('group', { name: 'Operation' }).getByRole('button', { name }).click();
        await drawn(page);
        await expect(read('open')).toHaveText('0');
      }
      // The first shape is its difference and the shared part, wherever the second one is.
      const first = volumes.get('Intersection')! + volumes.get('Difference')!;
      expect(volumes.get('Union')!, shapes).toBeGreaterThanOrEqual(first - 0.01);
    }
    const first = (v: Map<string, number>) => v.get('Intersection')! + v.get('Difference')!;
    expect(first(near), shapes).toBeCloseTo(first(far), 1);
  }
});

test('cutting: all pieces are closed and nothing is lost', async ({ page }) => {
  const { demo, read } = await open(page, 'cutting');
  await expect(demo.getByRole('button', { name: 'AVBD' })).toHaveAttribute('aria-pressed', 'true');
  const pieces = async () => number(await read('pieces').textContent());
  for (const [shape, solver] of [['duck', 'AVBD'], ['block', 'XPBD'], ['ring', 'Soft step']] as const) {
    await demo.getByRole('button', { name: solver }).click();
    await set(demo.getByLabel('Shape'), shape);
    for (let cut = 0; cut < 3; cut++) {
      const before = await pieces();
      await demo.getByRole('button', { name: 'Cut for me' }).click();
      await expect.poll(pieces, { message: `${shape}, cut ${cut}` }).toBeGreaterThan(before);
      await expect(read('open')).toHaveText('0');
      expect(number(await read('volume').textContent()), shape).toBeCloseTo(100, 1);
    }
  }
  await demo.getByRole('button', { name: 'Start again' }).click();
  await expect(read('pieces')).toHaveText('1');
});

test('cutting: a line across the shape cuts it, and one next to it does not', async ({ page }) => {
  const { demo, read } = await open(page, 'cutting');
  await set(demo.getByLabel('Shape'), 'block');
  const stage = (await demo.locator('canvas').boundingBox())!;
  const drag = async (from: [number, number], to: [number, number]) => {
    const at = ([x, y]: [number, number]) => [stage.x + x * stage.width, stage.y + y * stage.height] as const;
    await page.mouse.move(...at(from));
    await page.mouse.down();
    await page.mouse.move(...at(to), { steps: 5 });
    await page.mouse.up();
  };
  await drag([0.02, 0.05], [0.1, 0.4]);
  await expect(read('pieces')).toHaveText('1');
  await drag([0.5, 0.02], [0.5, 0.98]);
  await expect(read('pieces')).toHaveText('2');
  await expect(read('open')).toHaveText('0');
});

test('cutting: the slow cut shows three parts, and they fall in the end', async ({ page }) => {
  const { demo, read } = await open(page, 'one-cut');
  const step = demo.getByRole('slider', { name: 'Step' });
  for (let i = 0; i <= 7; i++) await set(step, String(i));
  await expect(read('open')).toHaveText('0');
  await expect(read('volume')).toHaveText('100.00 %');
  await expect(read('third')).not.toHaveText('–');
  const first = await snapshot(demo);
  await expect.poll(() => snapshot(demo)).not.toBe(first);
});

test('soft cutting: every solver can go on with the pieces', async ({ page }) => {
  const { demo, read } = await open(page, 'soft-cut');
  const pieces = async () => number(await read('pieces').textContent());
  for (const solver of ['VBD', 'XPBD', 'NeDO']) {
    await demo.getByRole('button', { name: solver }).click();
    await demo.getByRole('button', { name: 'Start again' }).click();
    await expect(read('pieces')).toHaveText('1');
    for (let cut = 0; cut < 2; cut++) {
      const before = await pieces();
      await demo.getByRole('button', { name: 'Cut for me' }).click();
      await expect.poll(pieces, { message: `${solver}, cut ${cut}` }).toBeGreaterThan(before);
    }
    expect(number(await read('volume').textContent()), solver).toBeCloseTo(100, 1);
    expect(number(await read('tetrahedra').textContent())).toBeGreaterThan(480);
    await expect(demo).toHaveAttribute('data-state', 'ready');
  }
});

test('soft cutting: the slow cut adds vertices and keeps the volume', async ({ page }) => {
  const { demo, read } = await open(page, 'soft-cut-steps');
  const step = demo.getByRole('slider', { name: 'Step' });
  await set(step, '0');
  const before = number(await read('tetrahedra').textContent());
  const vertices = number(await read('vertices').textContent());
  expect(number(await read('hit').textContent())).toBeGreaterThan(0);
  await set(step, '5');
  expect(number(await read('tetrahedra').textContent())).toBeGreaterThan(before);
  expect(number(await read('vertices').textContent())).toBeGreaterThan(vertices);
  await expect(read('volume')).toHaveText('100.00 %');
  await set(step, '6');
  const first = await snapshot(demo);
  await expect.poll(() => snapshot(demo)).not.toBe(first);
});

test('cutting: the block is still closed after 50 cuts', async ({ page }) => {
  const { demo, read } = await open(page, 'many-cuts');
  for (const ball of ['1', '2']) {
    await set(demo.getByLabel('Ball', { exact: true }), ball);
    await set(demo.getByRole('slider', { name: 'Cut' }), '50');
    await expect(read('open')).toHaveText('0');
    // Half of a ring as thick as the ball: π² · 0.3 · 0.15².
    const removed = (1 - number(await read('volume').textContent())) / (Math.PI ** 2 * 0.3 * 0.15 ** 2);
    expect(removed).toBeGreaterThan(0.8);
    expect(removed).toBeLessThan(1);
  }
});

test('ik: the address picks the method', async ({ page }) => {
  const { demo } = await open(page, 'ik', '#ccd');
  await expect(demo.getByRole('button', { name: 'CCD' })).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('[data-method="ccd"]')).toHaveAttribute('aria-current', 'true');
  await demo.getByRole('button', { name: 'Halley' }).click();
  await expect(page).toHaveURL(/#halley$/);
});

/** A picture of the canvas as text, to see whether it changes. */
const snapshot = (demo: Locator) =>
  demo.locator('canvas').first().evaluate((el: HTMLCanvasElement) => el.toDataURL());

for (const name of ['nedo-live', 'soft-live'] as const) {
  test(`${name}: the beam moves by itself and follows the pointer`, async ({ page }) => {
    const { demo } = await open(page, name);
    const first = await snapshot(demo);
    await expect.poll(() => snapshot(demo)).not.toBe(first);

    // Take the free end. The first beam of both demos hangs in the same view.
    const stage = (await demo.locator('canvas').first().boundingBox())!;
    const height = demo.locator('[data-value="height"]');
    const apart = demo.locator('[data-value="apart"]');
    await demo.getByRole('button', { name: /^Shake/ }).click();
    await page.waitForTimeout(800);
    await page.mouse.move(stage.x + stage.width * 0.8, stage.y + stage.height * 0.5);
    await page.mouse.down();
    await page.mouse.move(stage.x + stage.width * 0.8, stage.y + stage.height * 0.2, { steps: 8 });
    await page.waitForTimeout(500);
    await page.mouse.up();
    if (name === 'soft-live') {
      for (const value of await height.all()) expect(Math.abs(number(await value.textContent()))).toBeLessThan(1500);
    } else {
      expect(number(await apart.textContent())).toBeLessThan(400);
    }
  });
}

test('step by step demos play by themselves', async ({ page }) => {
  const { demo } = await open(page, 'bvh');
  const slider = demo.getByRole('slider', { name: 'Test' });
  await expect.poll(async () => Number(await slider.inputValue())).toBeGreaterThan(2);
});

test('dark colors reach the canvas and stay after a reload', async ({ page }) => {
  const { demo } = await open(page, 'contacts');
  const before = await snapshot(demo);
  await page.getByRole('button', { name: 'Toggle dark mode' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await expect.poll(() => snapshot(demo)).not.toBe(before);
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test('nothing is wider than a phone', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 800 });
  for (const name of NAMES) {
    await open(page, name);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(overflow, name).toBeLessThanOrEqual(0);
  }
});
