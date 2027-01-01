import { test, expect, type Locator } from '@playwright/test';
import { demos, drawn, number, openDemo, set, snapshot } from '../pages';

demos({
  'magnets-flat': 'magnets',
  magnets: 'magnets',
  'magnets-force': 'magnets',
  'magnets-iron': 'magnets',
  friction: 'friction',
  'friction-stick-slip': 'friction',
  'friction-direction': 'friction',
  'friction-naive': 'friction',
  'friction-spin': 'friction',
  'friction-heat': 'friction',
  stability: 'stability',
  'stability-methods': 'stability',
  'stability-net': 'stability',
});

/** All places of a stage, in steps of 12 pixels, where the pointer can take something. */
async function handles(stage: Locator) {
  await stage.scrollIntoViewIfNeeded();
  // Events inside of the page are much faster than thousands of moves of a real mouse.
  return stage.evaluate((el) => {
    const box = el.getBoundingClientRect();
    const found: { x: number; y: number }[] = [];
    for (let y = box.top + 12; y < box.bottom; y += 12) {
      for (let x = box.left + 12; x < box.right; x += 12) {
        el.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, bubbles: true }));
        if (el.style.cursor === 'grab') found.push({ x, y });
      }
    }
    return found;
  });
}

test('magnets-flat: a bar near another one snaps to it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'magnets', 'magnets-flat');
  await expect(read('jump')).toContainText('cm');
  await demo.getByRole('button', { name: 'Two bars' }).click();
  await expect(read('touching')).toContainText('0 of 2');
  const places = (await handles(demo.locator('canvas').first())).sort((a, b) => a.x - b.x);
  const [from, to] = [places[0], places.at(-1)!];
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x - 40, to.y, { steps: 40 });
  await page.mouse.up();
  await expect(read('touching')).toContainText('2 of 2');
  // Without magnetism nothing jumps, and with more friction the magnets have to be closer.
  await demo.getByRole('button', { name: 'Start again' }).click();
  await set(demo.getByLabel('Friction with the table'), '0.2');
  const far = number(await read('jump').textContent());
  await set(demo.getByLabel('Friction with the table'), '0.8');
  await expect.poll(async () => number(await read('jump').textContent())).toBeLessThan(far);
  await set(demo.getByLabel('Strength of the magnets'), '0');
  await expect(read('jump')).toHaveText('They never jump');
});

test('magnets: balls in a tray find each other', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'magnets', 'magnets');
  await demo.getByRole('button', { name: 'Balls in a tray' }).click();
  await expect.poll(async () => number(await read('touching').textContent()), { timeout: 20_000 }).toBeGreaterThan(8);
  expect(number(await read('steps').textContent())).toBeGreaterThan(500);
});

test('magnets-force: the force of dipoles falls with the fourth power', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'magnets', 'magnets-force');
  await demo.getByRole('button', { name: 'Balls with one dipole' }).click();
  await set(demo.getByLabel('Distance of the middles'), '1');
  expect(number(await read('slope').textContent())).toBeCloseTo(-4, 1);
  await demo.getByRole('button', { name: 'Bars with four dipoles' }).click();
  await set(demo.getByLabel('Distance of the middles'), '0');
  expect(number(await read('slope').textContent())).not.toBeCloseTo(-4, 1);
});

test('magnets-iron: iron pulls at both poles, and air at none', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'magnets', 'magnets-iron');
  const pull = async () => number(await read('pull').textContent());
  const [first, mirror] = [await pull(), number(await read('mirror').textContent())];
  expect(first / mirror).toBeGreaterThan(0.6);
  expect(first / mirror).toBeLessThan(1);
  await set(demo.getByLabel('Turn the magnet'), '270');
  expect((await pull()) / first).toBeCloseTo(1, 1);
  await set(demo.getByLabel('Permeability'), '0');
  await expect(read('pull')).toHaveText('0 mN');
});

test('friction: the block lets go at the angle of the formula', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction');
  await demo.getByRole('button', { name: 'Back to the start' }).click();
  const angle = demo.getByLabel('Angle of the ground');
  await expect(read('slip')).toHaveText('26.6°');
  await set(angle, '26.5');
  await expect(read('state')).toHaveText('rests');
  expect(await read('pull').textContent()).toBe(await read('friction').textContent());
  await set(angle, '27');
  await expect(read('state')).toContainText('slides');
  expect(number(await read('friction').textContent())).toBeLessThan(number(await read('pull').textContent()));
});

test('friction-stick-slip: the simulation agrees with the formulas', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction-stick-slip');
  const agree = async () => {
    for (const time of ['stick', 'slip']) {
      const formula = number(await read(`${time}Formula`).textContent());
      expect(Math.abs(number(await read(time).textContent()) - formula)).toBeLessThanOrEqual(0.02);
    }
  };
  // 2 (5 − 2.5) / (16 · 0.2) = 1.5625 s
  await expect(read('stickFormula')).toHaveText('1.56 s');
  await agree();
  await set(demo.getByLabel('Speed of the pull'), '0.4');
  await expect(read('stickFormula')).toHaveText('0.78 s');
  await agree();
});

test('friction-direction: only uneven ground turns the block', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction-direction');
  await demo.getByRole('button', { name: 'Even' }).click();
  await expect(read('lean')).toHaveText('0°');
  await expect(read('turned')).toHaveText('50° to 50°');
  // 3² / (2 · 0.3 · 9.81) = 1.53 m, and the simulation has short steps instead of none.
  expect(Math.abs(number(await read('way').textContent()) - 1.53)).toBeLessThan(0.02);
  await demo.getByRole('button', { name: 'Grain' }).click();
  await expect(read('turned')).toHaveText('50° to 0°');
  await demo.getByRole('button', { name: 'One way' }).click();
  const forward = number(await read('way').textContent());
  await set(demo.getByLabel('Direction of the marked block'), '180');
  expect(number(await read('way').textContent())).toBeLessThan(forward / 2);
});

test('friction-naive: only the closest point comes to rest', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction-naive');
  await expect(read('good')).toHaveText('0.000 m/s');
  expect(Math.abs(number(await read('bad').textContent()))).toBeGreaterThan(0.001);
  // With short steps, the way comes close to v² / 2μg.
  await set(demo.getByLabel('Time step'), '2');
  const exact = number(await read('exact').textContent());
  expect(Math.abs(number(await read('way').textContent()) - exact)).toBeLessThan(0.003);
});

test('friction-spin: the rim stops first, and the time goes both ways', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction-spin');
  const time = demo.getByLabel('Time');
  // 1 kg and 10 cm with μ = 0.1: I = 0.005 kg m², and friction brakes with 0.0654 and 0.0981 N m.
  await expect(read('point-stop')).toHaveText('never');
  await expect(read('face-stop')).toHaveText('2.29 s');
  await expect(read('rim-stop')).toHaveText('1.53 s');

  await set(time, '1.6');
  await expect(read('point-speed')).toHaveText('30.0 rad/s');
  await expect(read('face-speed')).toHaveText('9.1 rad/s');
  await expect(read('rim-speed')).toHaveText('0.0 rad/s');
  const before = await snapshot(demo);
  await set(time, '3');
  for (const id of ['face', 'rim']) {
    await expect(read(`${id}-speed`)).toHaveText('0.0 rad/s');
    await expect(read(`${id}-lost`)).toHaveText('2.25 J');
  }
  await expect(read('point-lost')).toHaveText('0.00 J');
  expect(await snapshot(demo)).not.toBe(before);
  // The same moment gives the same picture, from whichever side it is reached.
  await set(time, '1.6');
  await expect(read('face-speed')).toHaveText('9.1 rad/s');
  expect(await snapshot(demo)).toBe(before);

  // Twice the friction, half the time.
  await set(demo.getByLabel('Friction μ'), '0.2');
  await expect(read('face-stop')).toHaveText('1.15 s');
  await expect(read('rim-stop')).toHaveText('0.76 s');
});

test('friction-spin: plays once, pauses, and starts again', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction-spin');
  const time = async () => number(await demo.getByLabel('Time').inputValue());
  const first = await time();
  await expect.poll(time).toBeGreaterThan(first);
  await demo.getByRole('button', { name: 'Pause' }).click();
  await drawn(page);
  const paused = await time();
  await page.waitForTimeout(300);
  expect(await time()).toBe(paused);
  // At the end it stops by itself, and `Play` goes back to the start.
  await set(demo.getByLabel('Time'), '4.95');
  await demo.getByRole('button', { name: 'Play' }).click();
  await expect.poll(time).toBe(5);
  await expect(read('rim-speed')).toHaveText('0.0 rad/s');
  await demo.getByRole('button', { name: 'Play' }).click();
  await expect.poll(time).toBeLessThan(4);
});

test('friction-spin: does not move by itself for people who want no motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'friction', 'friction-spin');
  await expect(read('rim-speed')).toHaveText('0.0 rad/s');
  await expect(read('face-speed')).toHaveText('9.1 rad/s');
  const before = await snapshot(demo);
  await page.waitForTimeout(300);
  expect(await snapshot(demo)).toBe(before);
  await set(demo.getByLabel('Friction μ'), '0.05');
  await expect(read('rim-speed')).not.toHaveText('0.0 rad/s');
  expect(number(await demo.getByLabel('Time').inputValue())).toBe(1.6);
});

test('friction-heat: both tables get the same energy at different places', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'friction', 'friction-heat');
  const time = demo.getByLabel('Time');
  const hottest = async (id: string) => number(await read(`${id}-hottest`).textContent());
  await set(time, '1');
  // The puck on its rim loses its energy sooner.
  expect(number(await read('rim-lost').textContent())).toBeGreaterThan(number(await read('face-lost').textContent()));
  await set(time, '3');
  for (const id of ['face', 'rim']) {
    await expect(read(`${id}-lost`)).toHaveText('2.25 J');
    await expect(read(`${id}-heat`)).toHaveText('2.25 J');
  }
  // 3 Q / (2π R² c) = 4.3 °C at the edge of the face. The line below the rim is much hotter.
  expect(await hottest('face')).toBeCloseTo(4.3, 0);
  const line = await hottest('rim');
  expect(line).toBeGreaterThan(40);

  await demo.getByRole('button', { name: 'Heat spreads' }).click();
  await drawn(page);
  const soon = await hottest('rim');
  expect(soon).toBeLessThan(line / 3);
  const before = await snapshot(demo);
  await set(time, '7');
  // The puck rests, but its heat goes on.
  expect(await hottest('rim')).toBeLessThan(soon);
  await expect(read('rim-heat')).toHaveText('2.25 J');
  expect(await snapshot(demo)).not.toBe(before);
  await set(time, '3');
  expect(await snapshot(demo)).toBe(before);
});

test('friction-heat: does not move by itself for people who want no motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const { demo, read } = await openDemo(page, 'friction', 'friction-heat');
  await expect(read('face-heat')).toHaveText('2.25 J');
  const before = await snapshot(demo);
  await page.waitForTimeout(300);
  expect(await snapshot(demo)).toBe(before);
});

test('stability: the border decides, and a point can be dragged over it', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stability', 'stability');
  await expect(read('result')).toHaveText('calms down');
  // Euler with λ = −6 ± 8i: the longest step is 2 · 6 / 100 = 0.12 s.
  await expect(read('longest')).toHaveText('120 ms');
  await demo.getByRole('button', { name: 'Go to the border' }).click();
  await expect(read('result')).toHaveText('keeps swinging');
  await set(demo.getByLabel('Time step h'), '125');
  await expect(read('result')).toHaveText('explodes');
  await demo.getByRole('button', { name: 'Implicit Euler' }).click();
  await expect(read('result')).toHaveText('calms down');
  await expect(read('longest')).toHaveText('any');

  await demo.getByRole('button', { name: 'Explicit Euler' }).click();
  await set(demo.getByLabel('Time step h'), '100');
  const [point] = await handles(demo.locator('canvas').first());
  await page.mouse.move(point.x, point.y);
  await page.mouse.down();
  await page.mouse.move(point.x, point.y - 60, { steps: 5 });
  await page.mouse.up();
  await drawn(page);
  await expect(read('result')).toHaveText('explodes');
  expect(number(await demo.getByLabel('Stiffness k').inputValue())).toBeGreaterThan(150);
});

test('stability-methods: one drag moves the point in all pictures', async ({ page }) => {
  const { demo } = await openDemo(page, 'stability', 'stability-methods');
  const text = (id: string) => demo.locator(`[data-method="${id}"]`);
  await expect(text('euler')).toHaveText('Explicit Euler: 1.20');
  const before = await snapshot(demo);
  const stage = demo.locator('canvas').nth(1);
  const box = (await stage.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.up();
  await drawn(page);
  // The middle of the picture is z = −1, where explicit Euler lands exactly on 0.
  expect(number((await text('euler').textContent())!.split(':')[1])).toBeLessThan(0.05);
  expect(number((await text('exact').textContent())!.split(':')[1])).toBeCloseTo(Math.exp(-1), 1);
  expect(await snapshot(demo)).not.toBe(before);
});

test('stability-net: one stiff spring and small pieces need shorter steps', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'stability', 'stability-net');
  await expect(read('result')).toHaveText('stays calm');
  const soft = number(await read('longest').textContent());
  await set(demo.getByLabel('Spring in the middle'), '4');
  await expect(read('result')).toHaveText('explodes');
  expect(number(await read('longest').textContent())).toBeLessThan(soft);
  expect(number(await read('quick').textContent())).toBeLessThanOrEqual(number(await read('longest').textContent()));
  await demo.getByRole('button', { name: 'Heat in a rod' }).click();
  await expect(read('result')).toHaveText('stays calm');
  const few = number(await read('longest').textContent());
  await set(demo.getByLabel('Pieces of the rod'), '41');
  // Twice as many pieces with half of the width need a quarter of the step.
  expect(number(await read('longest').textContent()) / few).toBeCloseTo(0.25, 1);
  await expect(read('result')).toHaveText('explodes');
});
