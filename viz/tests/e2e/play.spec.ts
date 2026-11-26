import { expect, test } from '@playwright/test';

test('human play runs the WebAssembly simulator and responds to input', async ({ page }) => {
  const errors: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto('/');
  await page.getByTestId('human-play').click();
  await page.getByTestId('start-play').click();
  const hud = page.getByTestId('play-hud');
  await expect(hud).toContainText('ammo 15/45', { timeout: 15000 });
  const arena = page.getByTestId('play-arena');
  const box = (await arena.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.8, box.y + box.height * 0.5);
  await page.keyboard.down('KeyW');
  await page.mouse.down();
  await page.waitForTimeout(1500);
  await page.mouse.up();
  await page.keyboard.up('KeyW');
  // Shots were fired: the magazine is no longer full.
  await expect(hud).not.toContainText('ammo 15/45');
  await expect(hud).toContainText(/\d+\.\d s/);
  await page.screenshot({ path: 'test-results/human-play.png' });
  expect(errors).toEqual([]);
});
