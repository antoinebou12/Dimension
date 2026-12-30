import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { demos, number, openDemo, set } from '../pages';

demos({ ecs: 'ecs', 'ecs-memory': 'ecs', 'ecs-file': 'ecs' });

test('ecs: a row moves to another table and back', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ecs');
  await set(demo.getByLabel('Entity'), '4');
  await expect(read('tables')).toHaveText('4');
  await expect(read('moved')).toHaveText('3');
  await expect(read('place')).toHaveText('Table 2, row 2');

  await demo.getByLabel('Velocity').uncheck();
  await expect(read('moved')).toHaveText('2');
  await expect(read('place')).not.toContainText('Table 2');
  await expect(demo.locator('.caption')).toContainText('Bird, fills the gap');
  await demo.getByLabel('Velocity').check();
  await expect(read('place')).toHaveText('Table 2, row 3');

  await demo.getByRole('slider', { name: 'Step' }).fill('5');
  await expect(demo.locator('.caption')).toContainText('velocity');
});

test('ecs-memory: columns load fewer lines', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ecs', 'ecs-memory');
  await demo.getByRole('slider', { name: 'Entity' }).fill('16');
  await expect(read('objects')).toHaveText('16');
  await expect(read('columns')).toHaveText('6');
  await expect(read('used')).toHaveText('38 % and 100 %');
});

test('ecs-file: opens a file, saves it, and refuses others', async ({ page }) => {
  const { demo, read } = await openDemo(page, 'ecs', 'ecs-file');
  const text = demo.locator('.entity-file');
  await text.locator('[data-table="1"][data-component="Velocity"][data-row="0"]').hover();
  await expect(demo.locator('.caption')).toHaveText('Table 2, row 1 of Velocity.');

  const example = readFileSync('../docs/ecs-format.md', 'utf8').split('```json')[1].split('```')[0];
  const file = (name: string, content: string) => ({ name, mimeType: 'application/json', buffer: Buffer.from(content) });
  await demo.locator('input[type=file]').setInputFiles(file('example.json', example));
  await expect(read('entities')).toHaveText('4');
  await expect(text).toContainText('"Barrel"');

  const download = page.waitForEvent('download');
  await demo.getByRole('button', { name: 'Save this file' }).click();
  const saved = JSON.parse(readFileSync(await (await download).path(), 'utf8'));
  expect(saved.format).toBe('dimension.ecs/v1');
  expect(number(await read('size').textContent())).toBeGreaterThan(1);

  await demo.locator('input[type=file]').setInputFiles(file('other.json', '{"format": "gltf"}'));
  await expect(demo.locator('.caption')).toContainText('dimension.ecs/v1');
  await expect(read('entities')).toHaveText('4');
});
