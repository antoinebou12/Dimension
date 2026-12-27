import { test, expect, type Locator } from '@playwright/test';
import { demos, number, openDemo, set, snapshot } from '../pages';

demos({ urdf: 'urdf', 'urdf-joint': 'urdf', 'urdf-own': 'urdf', 'urdf-inertia': 'urdf' });

const text = (demo: Locator) => demo.locator('textarea');
const change = async (demo: Locator, from: string, to: string) => {
  const old = await text(demo).inputValue();
  expect(old).toContain(from);
  await text(demo).fill(old.replace(from, to));
};

test('urdf: the sliders come from the file and follow its limits', async ({ page }) => {
  const { demo } = await openDemo(page, 'urdf');
  await expect(demo.locator('.joint-sliders input')).toHaveCount(3);
  const elbow = demo.getByRole('slider', { name: /^elbow/ });
  await expect(elbow).toHaveAttribute('max', '138');
  await set(elbow, '90');
  await change(demo, 'lower="-2.4" upper="2.4"', 'lower="-2.4" upper="1"');
  await expect(elbow).toHaveAttribute('max', '57');
  await expect(elbow).toHaveValue('57');
  await demo.getByRole('button', { name: 'Gripper' }).click();
  await expect(demo.getByRole('slider', { name: /^left/ })).toHaveAttribute('max', '45');
  await expect(demo.locator('.joint-sliders')).toContainText('0 mm');
  await demo.getByRole('button', { name: 'Rover' }).click();
  await expect(demo.locator('.joint-sliders input')).toHaveCount(6);
  await expect(demo.locator('.robot-tree')).toContainText('continuous');
});

test('urdf: a change of the text changes the picture at once', async ({ page }) => {
  const { demo } = await openDemo(page, 'urdf');
  const before = await snapshot(demo);
  await change(demo, 'size="0.07 0.07 0.36"', 'size="0.07 0.07 0.1"');
  await expect(demo.locator('.xml-problems')).toContainText('No mistakes');
  await expect.poll(() => snapshot(demo)).not.toBe(before);
});

test('urdf: each mistake is found with its line', async ({ page }) => {
  const { demo } = await openDemo(page, 'urdf');
  const list = demo.getByRole('combobox', { name: 'Make a mistake' });
  for (const robot of ['Arm', 'Gripper', 'Rover']) {
    await demo.getByRole('button', { name: robot, exact: true }).click();
    for (const [mistake, message] of [
      ['bracket', 'needs a >'],
      ['name', 'there is no link with the name'],
      ['roots', 'hang on nothing'],
      ['loop', 'loop'],
      ['axis', 'length 0'],
      ['inertia', 'no solid body has this inertia'],
    ]) {
      await set(list, mistake);
      await expect(demo.locator('.xml-problems'), `${robot}, ${mistake}`).toContainText(message);
      await expect(demo.locator('.xml-problems button').first()).toHaveText(/^Line \d+$/);
      await expect(demo.locator(mistake === 'inertia' ? '.xml-marks .odd' : '.xml-marks .wrong').first()).toBeAttached();
    }
    await set(list, 'none');
    await expect(demo.locator('.xml-problems')).toContainText('No mistakes');
  }
  await demo.getByRole('button', { name: 'Arm', exact: true }).click();
  await set(list, 'limit');
  await expect(demo.locator('.xml-problems')).toContainText('needs a <limit>');
  // The button leads to the line of the joint without limits.
  await demo.locator('.xml-problems button').first().click();
  const selected = await text(demo).evaluate((el: HTMLTextAreaElement) => el.value.slice(el.selectionStart, el.selectionEnd));
  expect(selected).toContain('<joint name="waist"');
});

test('urdf-joint: the wrong order ends somewhere else', async ({ page }) => {
  const { demo } = await openDemo(page, 'urdf', 'urdf-joint');
  const step = demo.getByRole('slider', { name: 'Step' });
  await step.press('End');
  await expect(demo.locator('.caption')).toContainText('Now the joint moves');
  await expect(demo.locator('mark')).toHaveText('<axis xyz="0 0 1"/>');
  await demo.getByRole('button', { name: 'Back' }).click();
  await expect(demo.locator('.caption')).toContainText('around the z axis of the parent');
  await demo.getByRole('button', { name: /^Own axes/ }).click();
  await expect(demo.locator('.caption')).toContainText('roll turns the child by 60° around its own x axis');
  await demo.getByRole('button', { name: /^Mistake/ }).click();
  await expect(demo.locator('.caption')).toContainText('another place');
});

test('urdf-own: every step is a robot without mistakes', async ({ page }) => {
  const { demo } = await openDemo(page, 'urdf', 'urdf-own');
  const steps: [string, number][] = [['Base', 0], ['Place and color', 0], ['Pole', 1], ['Head', 2], ['Masses', 2]];
  for (const [i, [name, count]] of steps.entries()) {
    await demo.getByRole('button', { name: `${i + 1}. ${name}` }).click();
    await expect(demo.locator('.caption')).toContainText(`Step ${i + 1}:`);
    await expect(demo.locator('.xml-problems')).toContainText('No mistakes');
    await expect(demo.locator('.joint-sliders input')).toHaveCount(count);
  }
  await expect(demo.locator('.xml-marks .new')).toHaveCount(12);
});

test('urdf-inertia: a ball is the same around every axis', async ({ page }) => {
  const { demo } = await openDemo(page, 'urdf', 'urdf-inertia');
  const moments = async () => (await demo.locator('.triple .caption').allTextContents()).map((t) => number(t.split(' = ')[1]));
  const box = await moments();
  // A box of 1 kg with sides of 30, 12 and 6 cm.
  expect(box).toEqual([0.0015, 0.0078, 0.0087]);
  await demo.getByRole('button', { name: 'Ball' }).click();
  const ball = await moments();
  expect(new Set(ball).size).toBe(1);
  await expect(demo.locator('.written')).toContainText('ixx="0.00576"');
});
