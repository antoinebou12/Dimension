import { test, expect } from '@playwright/test';
import { demos, number, openDemo, set } from '../pages';

demos({ topology: 'topology', 'topology-mug': 'topology', 'topology-band': 'topology', 'topology-loops': 'topology', 'topology-angles': 'topology' });

test('topology: the result only depends on the holes and borders', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'topology');
  const triangles = demo.getByRole('slider', { name: 'Triangles' });
  for (const [shape, euler, holes, borders, sides] of [
    ['Ball', '2', '0', '0', '2'], ['Cube', '2', '0', '0', '2'], ['Ring', '0', '1', '0', '2'], ['Mug', '0', '1', '0', '2'],
    ['Two rings', '−2', '2', '0', '2'], ['Three rings', '−4', '3', '0', '2'], ['Band', '0', '0', '2', '2'], ['Möbius strip', '0', '0', '1', '1'],
  ]) {
    await demo.getByRole('button', { name: shape, exact: true }).click();
    let before = 0;
    for (const detail of ['0', '3']) {
      await set(triangles, detail);
      await expect(read('euler'), shape).toHaveText(euler);
      await expect(read('holes'), shape).toHaveText(holes);
      await expect(read('borders'), shape).toHaveText(borders);
      await expect(read('sides'), shape).toHaveText(sides);
      const faces = Number((await read('faces').textContent())!.replace(/\s/g, ''));
      expect(faces, shape).toBeGreaterThan(before);
      before = faces;
    }
  }
});

test('topology-mug: every shape in between has one hole', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'topology', 'topology-mug');
  const slider = demo.getByRole('slider', { name: 'From mug to ring' });
  for (const at of ['0', '30', '45', '60', '85', '100']) {
    await set(slider, at);
    await expect(read('holes'), at).toHaveText('1');
    await expect(read('euler'), at).toHaveText('0');
  }
});

test('topology-band: only a hole can hold a band', async ({ page }) => {
  test.slow();
  const { demo, read } = await openDemo(page, 'topology', 'topology-band');
  for (const [band, end] of [['ball', 'shrank to a point'], ['patch', 'shrank to a point'], ['tube', 'is stuck'], ['hole', 'is stuck'], ['both', 'is stuck']]) {
    await set(demo.getByLabel('Band', { exact: true }), band);
    await expect(read('state'), band).toHaveText(end, { timeout: 40_000 });
  }
  expect(number(await read('length').textContent())).toBeGreaterThan(3);
});

test('topology-loops: two loops for each hole', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'topology', 'topology-loops');
  const step = demo.getByRole('slider', { name: 'Step' });
  for (const [shape, loops] of [['Ball', 0], ['Ring', 2], ['Mug', 2], ['Two rings', 4], ['Three rings', 6]] as const) {
    await demo.getByRole('button', { name: shape, exact: true }).click();
    await set(step, (await step.getAttribute('max'))!);
    await expect(read('loops'), shape).toHaveText(String(loops));
    await expect(read('left'), shape).toHaveText(String(loops));
    const [edges, tree, cotree] = await Promise.all(['edges', 'tree', 'cotree'].map(async (name) => Number((await read(name).textContent())!.replace(/\s/g, ''))));
    expect(tree + cotree + loops, shape).toBe(edges);
  }
});

test('topology-angles: bending does not change the sum', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'topology', 'topology-angles');
  const bend = demo.getByRole('slider', { name: 'Bend' });
  for (const [shape, sum] of [['Cube', '720°'], ['Ball', '720°'], ['Ring', '0°'], ['Mug', '0°'], ['Two rings', '−720°']]) {
    await demo.getByRole('button', { name: shape, exact: true }).click();
    const seen = new Set<string>();
    for (const at of ['0', '60', '100']) {
      await set(bend, at);
      await expect(read('sum'), shape).toHaveText(sum);
      seen.add((await read('less').textContent())!);
    }
    expect(seen.size, shape).toBeGreaterThan(1);
  }
});
