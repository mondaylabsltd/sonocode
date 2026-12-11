import { expect, test } from '@playwright/test';
import { MESSAGE } from '../playwright.config';

for (const lang of ['en', 'zh'] as const) {
	const base = lang === 'zh' ? '/zh' : '';

	test(`receive a message from the microphone (${lang})`, async ({ page }) => {
		const errors: string[] = [];
		page.on('pageerror', (e) => errors.push(String(e)));
		await page.goto(`${base}/recv`);
		await page
			.getByRole('button', { name: lang === 'zh' ? '开始收听' : 'Start listening' })
			.click();
		await expect(page.locator('[data-result]')).toBeVisible({ timeout: 60_000 });
		await expect(page.locator('[data-text]')).toHaveText(MESSAGE);
		expect(errors).toEqual([]);
	});

	test(`the sender plays a message (${lang})`, async ({ page }) => {
		const errors: string[] = [];
		page.on('pageerror', (e) => errors.push(String(e)));
		await page.goto(`${base}/send?text=hello`);
		await expect(page.locator('.pill.live')).toBeVisible({ timeout: 15_000 });
		await page.getByRole('button', { name: lang === 'zh' ? /^极快/ : /^Fastest/ }).click();
		await page.getByRole('button', { name: lang === 'zh' ? '暂停' : 'Pause', exact: true }).click();
		await expect(page.locator('.pill.live')).toHaveCount(0);
		expect(errors).toEqual([]);
	});

	test(`home page (${lang})`, async ({ page }) => {
		await page.goto(`${base}/`);
		await expect(page.locator('h1')).toContainText(lang === 'zh' ? '声音' : 'sound');
		await expect(page.locator('table.speeds-table tbody tr')).toHaveCount(5);
	});
}
